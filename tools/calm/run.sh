#!/bin/bash
cd "$(dirname "$0")/../.."
seeds=${1:-1}
out=target/calm; mkdir -p $out
for k in none invest rate stock fiscal wealth credit borrow save mood busy,outlook margin equity dear homes shed; do
  n=${k//,/_}; mkdir -p $out/$n
  NI_ABLATE=$k tools/build.sh run --release -p ni-server --example trials -- tools/calm/calm_econ.json $out/$n 12 $seeds > $out/$n.log 2>&1
  echo "$n rc $?"
done
python3 tools/calm/table.py $out/*/calm_econ.json
