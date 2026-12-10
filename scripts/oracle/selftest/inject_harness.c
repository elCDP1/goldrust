/* Self-test harness for the oracle command injection.
 *
 * Runs the ORIGINAL pm_shared.c (with the Goldrust trace hook) against a
 * stub world, one command per tick, the way the engine's SV_RunCmd does:
 *
 *   1. CmdStart: GR_ScriptNext + GR_ApplyScriptCmd rewrite the usercmd
 *      (the same header the game library uses);
 *   2. the engine copies the command into the movement state, sets the frame
 *      time and old buttons;
 *   3. PM_Move( pmove, 1 ) runs; the trace hook records what it consumed;
 *   4. the engine copies the on-ground flag and the buttons back.
 *
 * The world is one flat floor at z = 0, empty space everywhere else. It proves
 * that a scripted command reaches the authoritative PM_Move and changes its
 * state. It does NOT prove parity with any real map; that needs the oracle
 * build running on the user's assets.
 *
 *   GOLDRUST_ORACLE_SCRIPT=<script.csv> GOLDRUST_ORACLE_PATH=<trace.csv> ./harness
 */
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "mathlib.h"
#include "const.h"
#include "usercmd.h"
#include "pm_defs.h"
#include "pm_movevars.h"
#include "pm_shared.h"
#include "goldrust_inject.h"

#define FLOOR_Z 0.0f
#define SET3( v, x, y, z ) do { (v)[0] = (x); (v)[1] = (y); (v)[2] = (z); } while( 0 )

static playermove_t pm;
static struct movevars_s harness_movevars;

static float hull_bottom( void )
{
	return pm.player_mins[pm.usehull][2];
}

static pmtrace_t stub_trace( float *start, float *end, int flags, int ignore )
{
	pmtrace_t tr;
	float s = start[2] + hull_bottom();
	float e = end[2] + hull_bottom();
	int i;
	(void)flags; (void)ignore;

	memset( &tr, 0, sizeof( tr ) );
	tr.fraction = 1.0f;
	tr.ent = -1;
	tr.inopen = 1;
	for( i = 0; i < 3; i++ )
		tr.endpos[i] = end[i];

	if( s < FLOOR_Z )
	{
		tr.allsolid = tr.startsolid = 1;
		tr.fraction = 0.0f;
		tr.ent = 0;
		for( i = 0; i < 3; i++ )
			tr.endpos[i] = start[i];
		return tr;
	}
	if( e < FLOOR_Z )
	{
		tr.fraction = ( s - FLOOR_Z ) / ( s - e );
		for( i = 0; i < 3; i++ )
			tr.endpos[i] = start[i] + tr.fraction * ( end[i] - start[i] );
		tr.plane.normal[2] = 1.0f;
		tr.ent = 0;
	}
	return tr;
}

static int stub_test_position( float *pos, pmtrace_t *tr )
{
	if( tr )
		*tr = stub_trace( pos, pos, 0, -1 );
	return pos[2] + hull_bottom() < FLOOR_Z ? 0 : -1;
}

static int stub_contents( float *p, int *truecontents )
{
	(void)p;
	if( truecontents )
		*truecontents = CONTENTS_EMPTY;
	return CONTENTS_EMPTY;
}
static int stub_true_contents( float *p ) { (void)p; return CONTENTS_EMPTY; }
static const char *stub_info( const char *s, const char *key ) { (void)s; (void)key; return ""; }
static void stub_printf( const char *fmt, ... ) { (void)fmt; }
static double stub_time( void ) { return 0.0; }
static int stub_random_long( int lo, int hi ) { (void)hi; return lo; }
static float stub_random_float( float lo, float hi ) { (void)hi; return lo; }
static int stub_file_size( const char *name ) { (void)name; return -1; }
static const char *stub_trace_texture( int ground, float *vstart, float *vend )
{
	(void)ground; (void)vstart; (void)vend;
	return NULL; /* the stub floor has no texture */
}
static byte *stub_load_file( const char *name, int usehunk, int *length )
{
	(void)name; (void)usehunk;
	if( length )
		*length = 0;
	return NULL; /* no sound/materials.txt: texture types stay empty */
}
static void stub_free_file( void *buffer ) { (void)buffer; }
static void stub_play_sound( int c, const char *s, float v, float a, int f, int p ) { (void)c; (void)s; (void)v; (void)a; (void)f; (void)p; }

static void setup( void )
{
	memset( &pm, 0, sizeof( pm ) );
	memset( &harness_movevars, 0, sizeof( harness_movevars ) );

	harness_movevars.gravity = 800.0f;
	harness_movevars.stopspeed = 100.0f;
	harness_movevars.maxspeed = 320.0f;
	harness_movevars.spectatormaxspeed = 500.0f;
	harness_movevars.accelerate = 10.0f;
	harness_movevars.airaccelerate = 10.0f;
	harness_movevars.wateraccelerate = 10.0f;
	harness_movevars.friction = 4.0f;
	harness_movevars.edgefriction = 2.0f;
	harness_movevars.waterfriction = 1.0f;
	harness_movevars.entgravity = 1.0f;
	harness_movevars.bounce = 1.0f;
	harness_movevars.stepsize = 18.0f;
	harness_movevars.maxvelocity = 2000.0f;
	harness_movevars.footsteps = 0;

	pm.movevars = &harness_movevars;
	pm.server = 1;
	pm.runfuncs = 0;
	pm.multiplayer = 0;
	pm.movetype = MOVETYPE_WALK;
	pm.gravity = 1.0f;
	pm.friction = 1.0f;
	pm.maxspeed = 320.0f;
	pm.onground = -1;
	pm.usehull = 0;
	pm.view_ofs[2] = 28.0f;
	pm.numphysent = 1;
	pm.physents[0].info = 0;

	SET3( pm.player_mins[0], -16, -16, -36 );
	SET3( pm.player_maxs[0], 16, 16, 36 );
	SET3( pm.player_mins[1], -16, -16, -18 );
	SET3( pm.player_maxs[1], 16, 16, 18 );
	SET3( pm.player_mins[2], 0, 0, 0 );
	SET3( pm.player_maxs[2], 0, 0, 0 );
	SET3( pm.player_mins[3], -32, -32, -32 );
	SET3( pm.player_maxs[3], 32, 32, 32 );

	pm.PM_Info_ValueForKey = stub_info;
	pm.PM_TestPlayerPosition = stub_test_position;
	pm.Con_NPrintf = (void ( * )( int, char *, ... ))stub_printf;
	pm.Con_DPrintf = stub_printf;
	pm.Con_Printf = stub_printf;
	pm.Sys_FloatTime = stub_time;
	pm.PM_PointContents = stub_contents;
	pm.PM_TruePointContents = stub_true_contents;
	pm.PM_PlayerTrace = stub_trace;
	pm.RandomLong = stub_random_long;
	pm.RandomFloat = stub_random_float;
	pm.COM_FileSize = stub_file_size;
	pm.COM_LoadFile = stub_load_file;
	pm.COM_FreeFile = stub_free_file;
	pm.PM_PlaySound = stub_play_sound;
	pm.PM_TraceTexture = stub_trace_texture;

	/* Standing on the floor: origin.z = floor + 36. */
	SET3( pm.origin, 484.0f, 318.0f, FLOOR_Z + 36.0f + 1.0f );
	pm.onground = -1;
}

int main( void )
{
	int tick = 0, old_buttons = 0, on_ground = 0;
	int more = 1;
	float time_ms = 0.0f;

	setup();
	PM_Init( &pm );

	while( more && tick < 100000 )
	{
		usercmd_t ucmd;
		gr_cmd_t scripted;
		gr_start_t start;
		int first = 0;
		int status;

		/* A "real" client command: 50 ms, no input. */
		memset( &ucmd, 0, sizeof( ucmd ) );
		ucmd.msec = 50;

		/* CmdStart */
		status = GR_ScriptNext( &scripted, &start, &first );
		if( status == GR_SCRIPT_DONE )
			break;
		if( status == GR_SCRIPT_CMD )
		{
			if( first && start.has_origin )
			{
				SET3( pm.origin, start.origin[0], start.origin[1], start.origin[2] );
			}
			else if( first && start.has_dz )
			{
				pm.origin[2] += start.dz;
			}
			GR_ApplyScriptCmd( &scripted, &ucmd, on_ground );
		}
		else
			more = 0; /* no script: run one plain command and stop */

		/* SV_SetupPMove */
		pm.cmd = ucmd;
		pm.frametime = ucmd.msec / 1000.0f;
		time_ms += ucmd.msec;
		pm.time = time_ms;
		pm.oldbuttons = old_buttons;

		PM_Move( &pm, 1 );

		/* SV_FinishPMove */
		old_buttons = pm.cmd.buttons;
		on_ground = pm.onground != -1;
		if( on_ground )
			pm.flags |= FL_ONGROUND;
		else
			pm.flags &= ~FL_ONGROUND;
		tick++;
	}

	fprintf( stderr, "harness: ran %d ticks, final origin %.3f %.3f %.3f\n", tick, pm.origin[0], pm.origin[1], pm.origin[2] );
	return 0;
}
