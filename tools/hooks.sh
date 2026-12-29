#!/bin/bash
here=$(git rev-parse --show-toplevel) || exit 9
hooks=$(git rev-parse --path-format=absolute --git-common-dir)/hooks
mkdir -p "$hooks"
printf '#!/bin/bash\nexec bash "$(git rev-parse --show-toplevel)/tools/pre_push.sh" "$@"\n' > "$hooks/pre-push"
chmod +x "$hooks/pre-push"
echo "pre-push installed in $hooks"
