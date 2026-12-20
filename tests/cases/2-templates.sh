# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, templates and program, whose output is a file as it is. Every value is made up.

fresh
mkdir -p "$root/usr/share/remarkable/templates"
put /usr/share/remarkable/templates/Blank.template '{"made":"up"}\n'
put /usr/share/remarkable/templates/Lined.template '{"lines":1}\n'
put /usr/share/remarkable/templates/templates.json '{}\n'
put /usr/share/remarkable/templates/.hidden.template 'x\n'
same "templates: the .template files as tar makes them" templates
put /usr/bin/xochitl 'ELF made up\0with a zero\n'
same "program: the interface's program" program
