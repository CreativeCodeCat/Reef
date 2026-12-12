#!/bin/sh
set -eu

reef_bin="${1:-target/debug/reef}"

printf 'startup:-c-:\n'
time "$reef_bin" -c :

printf '\nstartup:-n:\n'
printf 'echo ok\n' | time "$reef_bin" -n >/dev/null

printf '\npipeline:\n'
time "$reef_bin" -c 'printf hi | wc -c' >/dev/null
