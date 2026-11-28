//! boto3 (AWS SDK for Python) application patterns through the shared
//! Python parser. boto3 builds its clients and resources at run time from
//! service models, so `boto3.client("s3").upload_file` is an ordinary
//! attribute call: these tests pin what the source shows and nothing more.

use mct_core::RelationKind::{Calls, Imports, References};
use mct_core::SymbolKind;

use crate::libraries::{evidence, has_relation, parse, relation};

const SOURCE: &str = r#"import boto3
from boto3.dynamodb.conditions import Key
from botocore.exceptions import ClientError


class StorageError(Exception):
    pass


class BucketStore:
    def __init__(self, bucket, session=None):
        self.session = session or boto3.Session(profile_name="app")
        self.s3 = self.session.client("s3", region_name="eu-west-1")
        self.bucket = bucket

    def upload(self, path, key):
        try:
            self.s3.upload_file(path, self.bucket, key)
        except ClientError as error:
            raise StorageError(key) from error

    def keys(self):
        paginator = self.s3.get_paginator("list_objects_v2")
        for page in paginator.paginate(Bucket=self.bucket):
            for item in page.get("Contents", []):
                yield item["Key"]


def recent_orders(table_name, customer):
    table = boto3.resource("dynamodb").Table(table_name)
    return table.query(KeyConditionExpression=Key("customer").eq(customer))


def queue_url(name):
    sqs = boto3.client("sqs")
    return sqs.get_queue_url(QueueName=name)["QueueUrl"]
"#;

#[test]
fn boto3_clients_resources_and_errors_are_indexed() {
    let parsed = parse("app/storage.py", SOURCE);
    // The SDK entry points are calls through the imported `boto3` module.
    for (from, to) in [
        ("__init__", "Session"),
        ("recent_orders", "resource"),
        ("queue_url", "client"),
    ] {
        relation(&parsed, from, Calls, to);
        let target = evidence(&parsed, from, Calls, to).expect("module evidence");
        assert_eq!(target.module.as_deref(), Some("boto3"), "{from} -> {to}");
    }
    // Service operations are attribute calls on a client or resource the
    // syntax cannot type, so they carry no module or class claim.
    for (from, to) in [
        ("__init__", "client"),
        ("upload", "upload_file"),
        ("keys", "get_paginator"),
        ("keys", "paginate"),
        ("recent_orders", "Table"),
        ("recent_orders", "query"),
        ("queue_url", "get_queue_url"),
    ] {
        relation(&parsed, from, Calls, to);
        let target = evidence(&parsed, from, Calls, to);
        assert!(
            target
                .as_ref()
                .is_none_or(|t| t.module.is_none() && t.qualifier.is_none()),
            "{from} -> {to}: {target:?}"
        );
    }
    // Condition builders and botocore errors are imported names.
    for name in ["boto3", "Key", "ClientError"] {
        relation(&parsed, "storage", Imports, name);
    }
    relation(&parsed, "recent_orders", Calls, "Key");
    relation(&parsed, "upload", Calls, "StorageError");
    relation(&parsed, "upload", References, "ClientError");
    // The service name is a string, never a symbol.
    for service in ["s3", "dynamodb", "sqs"] {
        assert!(!has_relation(&parsed, Calls, service), "{service}");
        assert!(!has_relation(&parsed, References, service), "{service}");
    }
    let fields: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Field)
        .map(|s| s.name.as_str())
        .collect();
    for field in ["session", "s3", "bucket"] {
        assert!(fields.contains(&field), "{field}");
    }
}
