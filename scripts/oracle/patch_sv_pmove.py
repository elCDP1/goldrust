#!/usr/bin/env python3
"""Inject the oracle command script into the server's SV_RunCmd.

The authoritative movement call is `pfnPM_Move(pmove, true)` from
SV_RunCmd. The client's usercmd arrives over the network, which is why the
first capture path needed a real keyboard: nothing in the engine could
rewrite the command. This hook replaces the usercmd of every authoritative
move with the next row of a script, after the long-command split and before
`pfnCmdStart` and `SV_SetupPMove`. Both the game callbacks and PM_Move then
see the same command, and one script row maps to exactly one movement call.

The hook is off unless GOLDRUST_ORACLE_SCRIPT names a script file. The patch
is applied to a copy of vendor/xash3d-fwgs, never to vendor/ itself.

Usage:
    patch_sv_pmove.py FILE            apply (idempotent)
    patch_sv_pmove.py --revert FILE   remove
"""

import sys
from pathlib import Path

BEGIN = "/* GOLDRUST_ORACLE_CMD_BEGIN */"
END = "/* GOLDRUST_ORACLE_CMD_END */"
CALL = "\tGR_OracleInject( cl, ucmd );\t" + BEGIN.replace("BEGIN", "CALL_BEGIN")

ANCHOR_FN = "/*\n===========\nSV_RunCmd\n===========\n*/"
ANCHOR_CALL = "\tif( !FBitSet( cl->flags, FCL_FAKECLIENT ))\n\t\tSV_SetupMoveInterpolant( cl );"

HOOK = r"""/* GOLDRUST_ORACLE_CMD_BEGIN */
/* Scripted usercmd injection for oracle captures. See scripts/oracle. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>

typedef struct goldrust_cmd_s
{
	int	msec;
	int	buttons;
	float	forwardmove;
	float	sidemove;
	float	upmove;
	int	autojump;
} goldrust_cmd_t;

static struct
{
	int		tried;
	int		enabled;
	goldrust_cmd_t	*cmds;
	int		count;
	int		capacity;
	int		index;
	char		done_path[1024];
	float		spawn_z;
	int		spawn_applied;
} gr_oracle;

static void GR_OracleFinish( const char *reason )
{
	FILE	*f;

	if( gr_oracle.done_path[0] == '\0' )
		return;

	f = fopen( gr_oracle.done_path, "w" );
	if( !f )
		return;

	fprintf( f, "consumed=%d\nrows=%d\nreason=%s\n", gr_oracle.index, gr_oracle.count, reason );
	fclose( f );
}

static int GR_OracleRow( char *line, goldrust_cmd_t *out )
{
	char	*p = line, *end;
	long	msec, buttons;
	float	forward, side, up;
	long	autojump;

	msec = strtol( p, &end, 10 );
	if( end == p || *end != ',' ) return 0;
	p = end + 1;
	buttons = strtol( p, &end, 10 );
	if( end == p || *end != ',' ) return 0;
	p = end + 1;
	forward = strtof( p, &end );
	if( end == p || *end != ',' ) return 0;
	p = end + 1;
	side = strtof( p, &end );
	if( end == p || *end != ',' ) return 0;
	p = end + 1;
	up = strtof( p, &end );
	if( end == p || *end != ',' ) return 0;
	p = end + 1;
	autojump = strtol( p, &end, 10 );
	if( end == p ) return 0;

	if( msec < 1 || msec > 250 || buttons < 0 || buttons > 0xffff )
		return 0;
	if( !isfinite( forward ) || !isfinite( side ) || !isfinite( up ))
		return 0;
	if( forward < -1000.0f || forward > 1000.0f )
		return 0;
	if( side < -1000.0f || side > 1000.0f )
		return 0;
	if( up < -1000.0f || up > 1000.0f )
		return 0;

	out->msec = (int)msec;
	out->buttons = (int)buttons;
	out->forwardmove = forward;
	out->sidemove = side;
	out->upmove = up;
	out->autojump = (autojump != 0);
	return 1;
}

static void GR_OracleLoad( void )
{
	const char	*path, *done;
	FILE		*f;
	char		line[1024];
	int		number = 0;

	if( gr_oracle.tried )
		return;
	gr_oracle.tried = 1;

	path = getenv( "GOLDRUST_ORACLE_SCRIPT" );
	if( !path || !path[0] )
		return;

	done = getenv( "GOLDRUST_ORACLE_DONE" );
	if( done && done[0] )
	{
		if( strlen( done ) >= sizeof( gr_oracle.done_path ))
			Sys_Error( "goldrust: GOLDRUST_ORACLE_DONE is too long" );
		strcpy( gr_oracle.done_path, done );
	}

	f = fopen( path, "rt" );
	if( !f )
		Sys_Error( "goldrust: cannot open script %s", path );

	while( fgets( line, sizeof( line ), f ))
	{
		char	*p = line;
		goldrust_cmd_t row;

		number++;
		while( *p == ' ' || *p == '\t' ) p++;

		if( *p == '#' )
		{
			if( !strncmp( p, "# spawn_z=", 10 ))
				gr_oracle.spawn_z = strtof( p + 10, NULL );
			continue;
		}
		if( *p == '\0' || *p == '\n' || *p == '\r' )
			continue;
		if( !strncmp( p, "msec,", 5 ))
			continue; /* column header */

		if( !GR_OracleRow( p, &row ))
		{
			fclose( f );
			Sys_Error( "goldrust: bad script row %d in %s", number, path );
		}

		if( gr_oracle.count == gr_oracle.capacity )
		{
			int		capacity = gr_oracle.capacity ? gr_oracle.capacity * 2 : 256;
			goldrust_cmd_t *grown;

			grown = realloc( gr_oracle.cmds, capacity * sizeof( *grown ));
			if( !grown )
			{
				fclose( f );
				Sys_Error( "goldrust: out of memory loading %s", path );
			}
			gr_oracle.cmds = grown;
			gr_oracle.capacity = capacity;
		}
		gr_oracle.cmds[gr_oracle.count++] = row;
	}

	fclose( f );

	if( gr_oracle.count == 0 )
		Sys_Error( "goldrust: script %s has no commands", path );

	gr_oracle.enabled = 1;
	Con_Printf( "goldrust: oracle script %s, %d commands\n", path, gr_oracle.count );
}

static void GR_OracleInject( sv_client_t *cl, usercmd_t *ucmd )
{
	goldrust_cmd_t	*row;

	GR_OracleLoad();
	if( !gr_oracle.enabled )
		return;

	/* Script exhausted: the last command was recorded by the previous move,
	   so end the process now. The trace hook flushes every tick, and the
	   marker file states how many commands the server consumed. */
	if( gr_oracle.index >= gr_oracle.count )
	{
		GR_OracleFinish( "complete" );
		Sys_QuitImmediately( "goldrust: oracle script complete" );
	}

	row = &gr_oracle.cmds[gr_oracle.index++];

	if( !gr_oracle.spawn_applied )
	{
		gr_oracle.spawn_applied = 1;
		if( gr_oracle.spawn_z != 0.0f )
		{
			cl->edict->v.origin[2] += gr_oracle.spawn_z;
			SV_LinkEdict( cl->edict, false );
		}
		VectorClear( cl->edict->v.velocity );
	}

	ucmd->msec = row->msec;
	ucmd->buttons = row->buttons;
	if( row->autojump && FBitSet( cl->edict->v.flags, FL_ONGROUND ))
		ucmd->buttons |= 2; /* IN_JUMP */
	ucmd->forwardmove = row->forwardmove;
	ucmd->sidemove = row->sidemove;
	ucmd->upmove = row->upmove;

}
/* GOLDRUST_ORACLE_CMD_END */
"""

CALL_TEXT = "\n\t/* GOLDRUST_ORACLE_CALL_BEGIN */\n\tGR_OracleInject( cl, ucmd );\n\t/* GOLDRUST_ORACLE_CALL_END */\n"


def apply(path: Path) -> str:
    text = path.read_text(encoding="utf-8", newline="")
    if BEGIN in text:
        return "already patched"
    if ANCHOR_FN not in text:
        raise SystemExit(f"{path}: SV_RunCmd anchor not found")
    if ANCHOR_CALL not in text:
        raise SystemExit(f"{path}: SV_SetupMoveInterpolant anchor not found")

    text = text.replace(ANCHOR_FN, HOOK + "\n" + ANCHOR_FN, 1)
    text = text.replace(ANCHOR_CALL, CALL_TEXT.lstrip("\n") + ANCHOR_CALL, 1)
    path.write_text(text, encoding="utf-8", newline="")
    return "patched"


def revert(path: Path) -> str:
    text = path.read_text(encoding="utf-8", newline="")
    if BEGIN not in text:
        return "not patched"
    start = text.index(BEGIN)
    stop = text.index(END) + len(END)
    text = text[:start] + text[stop:]
    text = text.replace(CALL_TEXT.lstrip("\n"), "", 1)
    path.write_text(text, encoding="utf-8", newline="")
    return "reverted"


def main() -> int:
    args = sys.argv[1:]
    if not args:
        print(__doc__)
        return 2
    do_revert = "--revert" in args
    files = [a for a in args if a != "--revert"]
    if not files:
        print(__doc__)
        return 2
    for name in files:
        path = Path(name)
        if not path.is_file():
            raise SystemExit(f"{path}: not a file")
        print(f"{revert(path) if do_revert else apply(path)} {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
