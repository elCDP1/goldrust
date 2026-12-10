#!/usr/bin/env python3
"""Install the Goldrust usercmd injection into a *copy* of hlsdk-portable.

    python3 scripts/oracle/patch_cmdstart.py <hlsdk-copy-root> [--revert]

Adds `dlls/goldrust_inject.h` and a call at the top of `CmdStart()` in
`dlls/client.cpp`. The hook is compiled in always and does nothing unless
GOLDRUST_ORACLE_SCRIPT names a script file. Never patch vendor/ in place;
`patches/0002-oracle-cmd-injection.patch` is the diff this script produces.
"""

import os
import shutil
import sys

BEGIN = "/* GOLDRUST_INJECT_BEGIN */"
END = "/* GOLDRUST_INJECT_END */"

HOOK = r"""/* GOLDRUST_INJECT_BEGIN */
/* Opt-in oracle input: GOLDRUST_ORACLE_SCRIPT=<goldrust-script v1 file>.
   Rewrites the server-side usercmd before the engine copies it into the
   movement state, so buttons, view angles, move requests and the frame time
   all come from the script. Installed by scripts/oracle/patch_cmdstart.py. */
#include "goldrust_inject.h"

static void GR_InjectCmd( const edict_t *player, const struct usercmd_s *cmd )
{
	gr_cmd_t scripted;
	gr_start_t start;
	int first = 0;
	int status = GR_ScriptNext( &scripted, &start, &first );
	struct usercmd_s *target;

	if( status == GR_SCRIPT_OFF )
		return;
	if( status == GR_SCRIPT_DONE )
	{
		SERVER_COMMAND( "quit\n" );
		return;
	}

	if( first )
	{
		entvars_t *pev = (entvars_t *)&player->v;
		if( start.has_origin )
			UTIL_SetOrigin( pev, Vector( start.origin[0], start.origin[1], start.origin[2] ) );
		else if( start.has_dz )
			UTIL_SetOrigin( pev, pev->origin + Vector( 0, 0, start.dz ) );
	}

	/* The engine passes its own command as const only by convention. */
	target = (struct usercmd_s *)cmd;
	GR_ApplyScriptCmd( &scripted, target, ( player->v.flags & FL_ONGROUND ) != 0 );
}
/* GOLDRUST_INJECT_END */

"""

CALL = "\tGR_InjectCmd( player, cmd );\n\n"
ANCHOR = "void CmdStart( const edict_t *player, const struct usercmd_s *cmd, unsigned int random_seed )"
BODY_OPEN = "{\n"


def read(path):
    with open(path, "r", encoding="latin-1", newline="") as handle:
        text = handle.read()
    return "\r\n" in text, text.replace("\r\n", "\n")


def write(path, crlf, text):
    with open(path, "w", encoding="latin-1", newline="") as handle:
        handle.write(text.replace("\n", "\r\n") if crlf else text)


def patch(root):
    client = os.path.join(root, "dlls", "client.cpp")
    header = os.path.join(root, "dlls", "goldrust_inject.h")
    crlf, text = read(client)
    if BEGIN in text:
        raise SystemExit(f"{client}: already patched")

    here = os.path.dirname(os.path.abspath(__file__))
    shutil.copyfile(os.path.join(here, "goldrust_inject.h"), header)

    # Insert above the doc comment that precedes CmdStart, not between the two.
    index = text.index(ANCHOR)
    comment = text.rfind("/*\n=================", 0, index)
    if comment != -1 and index - comment < 600:
        index = comment
    text = text[:index] + HOOK + text[index:]

    index = text.index(ANCHOR)
    brace = text.index(BODY_OPEN, index) + len(BODY_OPEN)
    text = text[:brace] + CALL + text[brace:]

    write(client, crlf, text)
    print(f"patched {client}")


def revert(root):
    client = os.path.join(root, "dlls", "client.cpp")
    header = os.path.join(root, "dlls", "goldrust_inject.h")
    crlf, text = read(client)
    start = text.index(BEGIN)
    end = text.index(END) + len(END) + 2  # the marker line and the blank line
    text = text[:start] + text[end:]
    text = text.replace(CALL, "", 1)
    write(client, crlf, text)
    if os.path.exists(header):
        os.remove(header)
    print(f"reverted {client}")


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    root = sys.argv[1]
    if "--revert" in sys.argv[2:]:
        revert(root)
    else:
        patch(root)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
