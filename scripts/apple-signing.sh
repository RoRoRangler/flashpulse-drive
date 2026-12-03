# Shared by the Store packaging scripts. Signing material stays on the host.
identity() {
  security find-identity -v -p "$1" | awk -v pattern="$2" '$0 ~ pattern && !found {print $2; found=1} END {exit !found}'
}

profile() {
  python3 - "$1" "${2:-}" <<'PY'
import datetime, pathlib, plistlib, subprocess, sys
kind, override = sys.argv[1:]
mac = kind == 'mac'
root = pathlib.Path.home() / 'Library/Developer/Xcode/UserData/Provisioning Profiles'
paths = [pathlib.Path(override)] if override else root.glob('*.provisionprofile' if mac else '*.mobileprovision')
matches = []
for path in paths:
    decoded = subprocess.run(['security','cms','-D','-i',str(path)], capture_output=True)
    if decoded.returncode:
        continue
    key = r'Entitlements.com\.apple\.application-identifier' if mac else 'Entitlements.application-identifier'
    app = subprocess.run(['plutil','-extract',key,'raw','-'],input=decoded.stdout,capture_output=True)
    p = plistlib.loads(decoded.stdout)
    if not app.stdout.strip().endswith(b'.app.flashpulse.drive') or p['ExpirationDate'] <= datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None):
        continue
    if not mac and ('iOS' not in p['Platform'] or p.get('ProvisionedDevices') or p.get('ProvisionsAllDevices') or p['Entitlements'].get('get-task-allow')):
        continue
    matches.append((p['CreationDate'], path))
if not matches:
    sys.exit('No matching unexpired Store provisioning profile found.')
print(max(matches)[1])
PY
}

# Restrict distribution signing to certificates authorized by this profile.
distribution_identity() {
  local policy_file=$1 fingerprint available
  available=$(security find-identity -v -p codesigning)
  while read -r fingerprint; do
    if awk -v cert="$fingerprint" '$2 == cert && /"Apple Distribution:/ {found=1} END {exit !found}' <<< "$available"; then
      echo "$fingerprint"
      return
    fi
  done < <(python3 - "$policy_file" <<'PYCODE'
import hashlib, plistlib, sys
with open(sys.argv[1], 'rb') as stream:
    for certificate in plistlib.load(stream)['DeveloperCertificates']:
        print(hashlib.sha1(certificate).hexdigest().upper())
PYCODE
)
  echo 'No Apple Distribution identity matches the selected profile.' >&2
  return 1
}
