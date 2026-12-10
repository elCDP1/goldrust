#!/usr/bin/env python3
"""Insert the Goldrust oracle trace hook into a *copy* of hlsdk-portable.

    python3 scripts/oracle/patch_pm_shared.py <path/to/pm_shared.c> [--revert]

The hook is compiled in always and does nothing unless GOLDRUST_ORACLE_PATH is
set, so one build serves both normal play and capture. The real file is
vendor/hlsdk-portable/pm_shared/pm_shared.c; never patch that one in place.
`patches/0001-oracle-pmove-trace.patch` is the diff this script produces.
"""

import sys

BEGIN = "/* GOLDRUST_ORACLE_BEGIN */"
END = "/* GOLDRUST_ORACLE_END */"

CALL_BEGIN = "\tGR_OracleBegin( pmove, server );\n\n\t"
CALL_ROW = "\n\tGR_OracleTick( pmove, server );\n"

HOOK = r"""/* GOLDRUST_ORACLE_BEGIN */
/* Goldrust oracle trace, applied by scripts/oracle/patch_pm_shared.py.
   Opt-in: export GOLDRUST_ORACLE_PATH=/path/trace.csv. Without that variable
   this code only performs one getenv() per movement tick and writes nothing. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static FILE *gr_oracle_file = NULL;
static int gr_oracle_state = 0;	/* 0 = unchecked, 1 = off, 2 = on */
static unsigned long gr_oracle_tick = 0;

static void GR_OracleOpen( const playermove_t *pm )
{
	const char *path = getenv( "GOLDRUST_ORACLE_PATH" );
	const struct movevars_s *mv = pm->movevars;

	if( gr_oracle_state )
		return;
	if( !path || !*path )
	{
		gr_oracle_state = 1;
		return;
	}

	gr_oracle_file = fopen( path, "w" );
	if( !gr_oracle_file )
	{
		gr_oracle_state = 1;
		return;
	}
	gr_oracle_state = 2;

	fprintf( gr_oracle_file, "# goldrust-oracle v1\n" );
	fprintf( gr_oracle_file, "# map=%s\n", getenv( "GOLDRUST_ORACLE_MAP" ) ? getenv( "GOLDRUST_ORACLE_MAP" ) : "" );
	fprintf( gr_oracle_file, "# msec=%d\n", pm->cmd.msec );
	fprintf( gr_oracle_file, "# multiplayer=%d\n", pm->multiplayer ? 1 : 0 );
	fprintf( gr_oracle_file, "# start_origin=%.6f %.6f %.6f\n", pm->origin[0], pm->origin[1], pm->origin[2] );
	fprintf( gr_oracle_file, "# start_velocity=%.6f %.6f %.6f\n", pm->velocity[0], pm->velocity[1], pm->velocity[2] );
	fprintf( gr_oracle_file, "# start_angles=%.6f %.6f %.6f\n", pm->angles[0], pm->angles[1], pm->angles[2] );
	fprintf( gr_oracle_file, "# start_flags=%d\n", pm->flags );
	fprintf( gr_oracle_file, "# start_usehull=%d\n", pm->usehull );
	fprintf( gr_oracle_file, "# start_oldbuttons=%d\n", pm->oldbuttons );
	fprintf( gr_oracle_file, "# start_duck_time=%.1f\n", pm->flDuckTime );
	fprintf( gr_oracle_file, "# start_in_duck=%d\n", pm->bInDuck ? 1 : 0 );
	fprintf( gr_oracle_file, "# start_gravity=%.6f\n", pm->gravity );
	fprintf( gr_oracle_file, "# start_friction=%.6f\n", pm->friction );
	fprintf( gr_oracle_file, "# start_maxspeed=%.6f\n", pm->maxspeed );
	fprintf( gr_oracle_file, "# start_clientmaxspeed=%.6f\n", pm->clientmaxspeed );
	fprintf( gr_oracle_file, "# start_movetype=%d\n", pm->movetype );
	fprintf( gr_oracle_file, "# start_waterlevel=%d\n", pm->waterlevel );
	fprintf( gr_oracle_file, "# start_watertype=%d\n", pm->watertype );
	fprintf( gr_oracle_file, "# start_onground=%d\n", pm->onground );
	fprintf( gr_oracle_file, "# start_basevelocity=%.6f %.6f %.6f\n", pm->basevelocity[0], pm->basevelocity[1], pm->basevelocity[2] );
	fprintf( gr_oracle_file, "# start_view_ofs=%.6f %.6f %.6f\n", pm->view_ofs[0], pm->view_ofs[1], pm->view_ofs[2] );
	fprintf( gr_oracle_file, "# start_punchangle=%.6f %.6f %.6f\n", pm->punchangle[0], pm->punchangle[1], pm->punchangle[2] );
	fprintf( gr_oracle_file, "# start_reset_time=%.1f\n", 0.0 );
	if( mv )
	{
		fprintf( gr_oracle_file, "# mv_gravity=%.6f\n", mv->gravity );
		fprintf( gr_oracle_file, "# mv_stopspeed=%.6f\n", mv->stopspeed );
		fprintf( gr_oracle_file, "# mv_maxspeed=%.6f\n", mv->maxspeed );
		fprintf( gr_oracle_file, "# mv_spectatormaxspeed=%.6f\n", mv->spectatormaxspeed );
		fprintf( gr_oracle_file, "# mv_accelerate=%.6f\n", mv->accelerate );
		fprintf( gr_oracle_file, "# mv_airaccelerate=%.6f\n", mv->airaccelerate );
		fprintf( gr_oracle_file, "# mv_wateraccelerate=%.6f\n", mv->wateraccelerate );
		fprintf( gr_oracle_file, "# mv_friction=%.6f\n", mv->friction );
		fprintf( gr_oracle_file, "# mv_edgefriction=%.6f\n", mv->edgefriction );
		fprintf( gr_oracle_file, "# mv_waterfriction=%.6f\n", mv->waterfriction );
		fprintf( gr_oracle_file, "# mv_entgravity=%.6f\n", mv->entgravity );
		fprintf( gr_oracle_file, "# mv_bounce=%.6f\n", mv->bounce );
		fprintf( gr_oracle_file, "# mv_stepsize=%.6f\n", mv->stepsize );
		fprintf( gr_oracle_file, "# mv_maxvelocity=%.6f\n", mv->maxvelocity );
	}
	fprintf( gr_oracle_file, "tick,msec,buttons,forward,side,up,cax,cay,caz,ox,oy,oz,vx,vy,vz,ax,ay,az,onground,waterlevel,ducking,movetype,onladder,touched\n" );
	fflush( gr_oracle_file );
}

static void GR_OracleBegin( playermove_t *pm, int server )
{
	if( gr_oracle_state == 1 || !server )
		return;
	GR_OracleOpen( pm );
}

static void GR_OracleTick( playermove_t *pm, int server )
{
	int i;

	if( gr_oracle_state != 2 || !server )
		return;

	fprintf( gr_oracle_file, "%lu,%d,%d,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%.6f,%d,%d,%d,%d,%d,",
		gr_oracle_tick++, pm->cmd.msec, pm->cmd.buttons,
		pm->cmd.forwardmove, pm->cmd.sidemove, pm->cmd.upmove,
		pm->cmd.viewangles[0], pm->cmd.viewangles[1], pm->cmd.viewangles[2],
		pm->origin[0], pm->origin[1], pm->origin[2],
		pm->velocity[0], pm->velocity[1], pm->velocity[2],
		pm->angles[0], pm->angles[1], pm->angles[2],
		pm->onground, pm->waterlevel,
		( pm->flags & FL_DUCKING ) ? 1 : 0, pm->movetype,
		( pm->movetype == MOVETYPE_FLY && pm->onground == -1 ) ? 1 : 0 );

	for( i = 0; i < pm->numtouch; i++ )
	{
		int ent = pm->touchindex[i].ent;
		if( ent >= 0 && ent < pm->numphysent )
		{
			/* Model name, not the edict number: the number depends on what the
			   game library removes at spawn time, the model name does not. */
			const char *name = pm->physents[ent].name;
			fprintf( gr_oracle_file, i ? ";%s" : "%s", name ? name : "" );
		}
	}
	fprintf( gr_oracle_file, "\n" );
	fflush( gr_oracle_file );
}
/* GOLDRUST_ORACLE_END */

"""


def patch(path: str) -> None:
    with open(path, "r", encoding="latin-1", newline="") as handle:
        text = handle.read()
    crlf = "\r\n" in text
    text = text.replace("\r\n", "\n")

    if BEGIN in text:
        raise SystemExit(f"{path}: already patched")

    anchor = "void PM_Move( struct playermove_s *ppmove, int server )"
    index = text.index(anchor)
    text = text[:index] + HOOK + text[index:]

    index = text.index(anchor)
    call = "\tPM_PlayerMove( ( server != 0 ) ? true : false );"
    position = text.index(call, index)
    text = text[:position] + CALL_BEGIN + text[position:]

    friction = "\t\tpmove->friction = 1.0f;\n\t}\n"
    position = text.index(friction, position) + len(friction)
    text = text[:position - 1] + CALL_ROW + text[position - 1:]

    with open(path, "w", encoding="latin-1", newline="") as handle:
        handle.write(text.replace("\n", "\r\n") if crlf else text)
    print(f"patched {path}")


def revert(path: str) -> None:
    with open(path, "r", encoding="latin-1", newline="") as handle:
        text = handle.read()
    crlf = "\r\n" in text
    text = text.replace("\r\n", "\n")

    start = text.index(BEGIN)
    end = text.index(END) + len(END) + 1
    text = text[:start] + text[end:]
    text = text.replace(CALL_BEGIN, "\t")
    text = text.replace(CALL_ROW.lstrip("\n"), "")

    with open(path, "w", encoding="latin-1", newline="") as handle:
        handle.write(text.replace("\n", "\r\n") if crlf else text)
    print(f"reverted {path}")


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    path = sys.argv[1]
    if "--revert" in sys.argv[2:]:
        revert(path)
    else:
        patch(path)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
