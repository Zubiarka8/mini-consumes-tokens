from pathlib import Path

from archive.catalog import Catalog
from archive.config import make_session
from archive.objects import ObjectArchive


def sync_folder(folder, bucket, table, profile=None):
    session = make_session(profile)
    archive = ObjectArchive(session, bucket)
    catalog = Catalog(session, table)
    archive.ensure_bucket()
    remote = dict(archive.keys(prefix=""))
    for path in sorted(Path(folder).rglob("*")):
        key = path.relative_to(folder).as_posix()
        if path.is_file() and remote.get(key) != path.stat().st_size:
            archive.upload(str(path), key)
            catalog.record(bucket, key, path.stat().st_size)
    return [archive.share(item["key"]) for item in catalog.under(bucket, "", min_size=1)]
