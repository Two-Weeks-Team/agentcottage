"""Write the verified replay tree to a deterministic compressed tar."""

import gzip
from pathlib import Path
import sys
import tarfile


source = Path(sys.argv[1])
with Path(sys.argv[2]).open("xb") as output, gzip.GzipFile(
    filename="", fileobj=output, mode="wb", mtime=0
) as stream:
    with tarfile.open(fileobj=stream, mode="w", format=tarfile.USTAR_FORMAT) as archive:
        for path in sorted(source.rglob("*")):
            if not path.is_file():
                continue
            item = archive.gettarinfo(str(path), arcname=str(path.relative_to(source)))
            item.uid = item.gid = item.mtime = 0
            item.uname = item.gname = ""
            item.mode = 0o644
            with path.open("rb") as evidence:
                archive.addfile(item, evidence)
