#!/bin/bash
main=$(cd "$(git rev-parse --path-format=absolute --git-common-dir)/.." && pwd)
passed="$main/target/lap/passed"
code=(. ':!docs' ':!*.md' ':!.github')
tested() {
  for mark in "$passed/$1"-*; do
    [ -f "$mark" ] || continue
    at=${mark##*-}
    git cat-file -e "$at^{commit}" 2>/dev/null || continue
    git diff --quiet "$at" "$2" -- "${code[@]}" && return 0
  done
  return 1
}
while read -r _ sha ref _; do
  case "$ref" in
    refs/heads/main) need=quick ;;
    refs/heads/tested) need=full ;;
    *) continue ;;
  esac
  [ "$sha" = 0000000000000000000000000000000000000000 ] && continue
  if ! tested "$need" "$sha"; then
    echo "push refused: ${ref#refs/heads/} takes only code on which the $need set of tests has passed. Run tools/lap.sh $need in the tree that holds it."
    exit 1
  fi
done
exit 0
