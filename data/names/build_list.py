import sys
import zipfile
from collections import Counter
from pathlib import Path

MINIMUM_USES = 2000

uses = Counter()
with zipfile.ZipFile(sys.argv[1]) as archive:
    for member in archive.namelist():
        if not member.endswith(".txt"):
            continue
        for line in archive.read(member).decode("ascii").splitlines():
            name, _sex, count = line.split(",")
            uses[name.lower()] += int(count)

names = sorted(name for name, count in uses.items() if count >= MINIMUM_USES)
Path(__file__).with_name("names.txt").write_text("\n".join(names) + "\n")
print(f"{len(names)} names")
