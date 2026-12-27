from boto3.dynamodb.conditions import Attr, Key


class Catalog:
    """A DynamoDB table of archived objects, through the resource API."""

    def __init__(self, session, table_name):
        self.table = session.resource("dynamodb").Table(table_name)

    def record(self, bucket, key, size):
        self.table.put_item(Item={"bucket": bucket, "key": key, "size": size})

    def under(self, bucket, prefix, min_size=0):
        response = self.table.query(
            KeyConditionExpression=Key("bucket").eq(bucket) & Key("key").begins_with(prefix),
            FilterExpression=Attr("size").gte(min_size),
        )
        return response["Items"]
