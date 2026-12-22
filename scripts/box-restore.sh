#!/usr/bin/env bash
# box-restore.sh — bring a torn-down endpoint box back with its data.
#
#   ./scripts/box-restore.sh                       # staging
#   STAGE=prod ./scripts/box-restore.sh            # prod
#   DRY_RUN=1 STAGE=... ./scripts/box-restore.sh   # existing box: read the snapshot, change nothing on the box
#
# Creates the stack with deploy-staging.sh if it is not there, then copies the
# fleet database, the OTA images and /etc/supervictor/env from the stage's
# EBS snapshot onto the new box. Everything the box has in the database is
# REPLACED, so on a box that already holds uplinks this needs FORCE=1.
# The server certificate is not restored (it expires): run
# staging-letsencrypt.sh afterwards. DNS keeps its name, so boards reconnect
# without a reflash once the new address resolves.
#
#   SNAPSHOT   snapshot id (default: newest completed one tagged
#              Project=supervictor, Stage=$STAGE)
#   TAG        release to install when creating (default: newest)
#   FORCE=1    overwrite the database of a stack that already existed
#
# The snapshot is only read; delete it yourself when it is no longer wanted.
# Needs: aws, openssl, gh, and certs/ca/ca.key on this machine.
# shellcheck source=scripts/_lib.sh
. "$(dirname "$0")/_lib.sh"
LOG_TAG=restore
need aws python3
cd "$REPO_ROOT"

SNAPSHOT="${SNAPSHOT:-$(aws ec2 describe-snapshots --owner-ids self \
    --filters Name=tag:Project,Values=supervictor Name=tag:Stage,Values="$STAGE" Name=status,Values=completed \
    --query 'sort_by(Snapshots,&StartTime)[-1].SnapshotId' --output text)}"
[[ "$SNAPSHOT" == snap-* ]] || fail "no completed snapshot tagged Project=supervictor Stage=$STAGE — set SNAPSHOT"
log "restoring $STAGING_STACK from $SNAPSHOT"

if aws cloudformation describe-stacks --stack-name "$STAGING_STACK" >/dev/null 2>&1; then
    [ -n "${DRY_RUN:-}" ] || [ -n "${FORCE:-}" ] \
        || fail "$STAGING_STACK already exists; its database would be replaced. FORCE=1 to do that, DRY_RUN=1 to only read the snapshot"
else
    [ -z "${DRY_RUN:-}" ] || fail "DRY_RUN reads the snapshot through an existing box, and $STAGING_STACK does not exist"
    ./scripts/deploy-staging.sh
fi
INSTANCE_ID="$(staging_instance)"

log "waiting for $INSTANCE_ID to answer SSM"
for i in $(seq 1 60); do
    [ "$(aws ssm describe-instance-information --filters "Key=InstanceIds,Values=$INSTANCE_ID" \
        --query 'InstanceInformationList[0].PingStatus' --output text)" = Online ] && break
    [ "$i" -lt 60 ] || fail "$INSTANCE_ID never came online in SSM"
    sleep 5
done

AZ="$(aws ec2 describe-instances --instance-ids "$INSTANCE_ID" \
    --query 'Reservations[0].Instances[0].Placement.AvailabilityZone' --output text)"
VOLUME=""
# The temporary volume goes away however this ends; the snapshot stays.
cleanup() {
    [ -n "$VOLUME" ] || return 0
    log "removing temporary volume $VOLUME"
    aws ec2 detach-volume --volume-id "$VOLUME" >/dev/null 2>&1 || true
    if ! { aws ec2 wait volume-available --volume-ids "$VOLUME" && aws ec2 delete-volume --volume-id "$VOLUME"; }; then
        log "WARNING: delete volume $VOLUME by hand, it is billed"
    fi
}
trap cleanup EXIT
VOLUME="$(aws ec2 create-volume --snapshot-id "$SNAPSHOT" --availability-zone "$AZ" --volume-type gp3 \
    --tag-specifications "ResourceType=volume,Tags=[{Key=Name,Value=supervictor-$STAGE-restore-tmp},{Key=Project,Value=supervictor}]" \
    --query VolumeId --output text)"
aws ec2 wait volume-available --volume-ids "$VOLUME"
aws ec2 attach-volume --volume-id "$VOLUME" --instance-id "$INSTANCE_ID" --device /dev/sdf >/dev/null
aws ec2 wait volume-in-use --volume-ids "$VOLUME"

{
    printf 'VOL=%q DRY_RUN=%q\n' "${VOLUME/-/}" "${DRY_RUN:-}"
    cat <<'REMOTE'
set -euo pipefail
PART=/dev/disk/by-id/nvme-Amazon_Elastic_Block_Store_$VOL-part1
for _ in $(seq 1 30); do [ -e "$PART" ] && break; sleep 2; done
[ -e "$PART" ] || { echo "volume $VOL never appeared"; exit 1; }
OLD=$(mktemp -d)
trap 'umount "$OLD" 2>/dev/null || true; rmdir "$OLD" 2>/dev/null || true' EXIT
# nouuid: both roots can come from the same AMI and share an XFS UUID.
mount -o ro,nouuid "$PART" "$OLD"
SRC=$OLD/var/lib/private/supervictor
DST=/var/lib/private/supervictor
count() { python3 -I - "$1" <<'PY'
import sqlite3, sys
db = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro&immutable=1", uri=True)
for (t,) in db.execute("select name from sqlite_master where type='table' and name not like 'sqlite_%' order by 1").fetchall():
    print("  %s: last rowid %s" % (t, db.execute(f'select max(rowid) from "{t}"').fetchone()[0]))
PY
}
ls -l "$SRC" "$OLD/etc/supervictor/env"
echo "snapshot database:"; count "$SRC/supervictor.db"
[ -z "$DRY_RUN" ] || { echo "dry run: nothing changed"; exit 0; }
# The bootstrap may still be installing.
for _ in $(seq 1 60); do systemctl is-active --quiet supervictor-endpoint && break; sleep 5; done
systemctl is-active --quiet supervictor-endpoint || { echo "service never started: /var/log/bootstrap.log"; exit 1; }
systemctl stop supervictor-endpoint
rm -f "$DST"/supervictor.db*
cp -a "$SRC/." "$DST/"
# DynamicUser: the new box may have picked another uid.
chown -R --reference="$DST" "$DST"/*
install -m 0600 "$OLD/etc/supervictor/env" /etc/supervictor/env
systemctl start supervictor-endpoint
sleep 5
systemctl is-active supervictor-endpoint
REMOTE
} | ssm_run "$INSTANCE_ID" "restore from $SNAPSHOT" 1800

[ -z "${DRY_RUN:-}" ] || { log "dry run ok"; exit 0; }
log "restored. Next: STAGE=$STAGE ./scripts/staging-letsencrypt.sh"
