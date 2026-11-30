#!/usr/bin/env python3
"""Daily online backup of the Antediluvia production DB (SQLite backup API,
source opened read-only, the server keeps running). Keeps 14 days.
Installed by deploy/install_backup_timer.sh as /usr/local/bin/antediluvia-backup."""
import datetime, glob, os, sqlite3, sys

SRC = os.environ.get("ANTEDILUVIA_DB", "/var/lib/antediluvia/antediluvia.sqlite")
DIR = os.environ.get("ANTEDILUVIA_BACKUP_DIR", "/var/lib/antediluvia/backups")
KEEP = int(os.environ.get("ANTEDILUVIA_BACKUP_KEEP", "14"))

os.makedirs(DIR, exist_ok=True)
stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d-%H%M%SZ")
out = os.path.join(DIR, f"antediluvia-{stamp}.sqlite")
src = sqlite3.connect(f"file:{SRC}?mode=ro", uri=True)
dst = sqlite3.connect(out)
src.backup(dst)
ok = dst.execute("pragma integrity_check").fetchone()[0]
accounts = dst.execute("select count(*) from accounts").fetchone()[0]
dst.close()
src.close()
print(f"backup {out} integrity={ok} accounts={accounts}")
if ok != "ok":
    sys.exit(1)
for old in sorted(glob.glob(os.path.join(DIR, "antediluvia-*.sqlite")))[:-KEEP]:
    os.remove(old)
