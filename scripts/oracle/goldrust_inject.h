/* Goldrust oracle usercmd injection (opt-in, header only, C and C++).
 *
 * Reads a `goldrust-script v1` file and hands out one scripted usercmd per
 * authoritative server tick. The game library calls GR_ScriptNext() from
 * CmdStart(), which the engine runs for every server-side command before it
 * copies the command into the movement state. Client prediction never goes
 * through CmdStart, so predicted moves are not touched.
 *
 * Disabled unless GOLDRUST_ORACLE_SCRIPT names a script file. When it is
 * unset, GR_ScriptNext() costs one getenv() on the first call and returns
 * GR_SCRIPT_OFF afterwards.
 *
 * Installed by scripts/oracle/patch_cmdstart.py; see
 * patches/0002-oracle-cmd-injection.patch.
 */
#ifndef GOLDRUST_INJECT_H
#define GOLDRUST_INJECT_H

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "const.h"
#include "usercmd.h"

#define GR_INJECT_MAX_MSEC 50
#define GR_SCRIPT_HEADER "tick,msec,buttons,forward,side,up,pitch,yaw,roll,autojump"

typedef struct gr_cmd_s
{
	int   msec;
	int   buttons;
	float forward;
	float side;
	float up;
	float angles[3];
	int   autojump;
} gr_cmd_t;

typedef struct gr_start_s
{
	int   has_origin;
	float origin[3];
	int   has_dz;
	float dz;
} gr_start_t;

enum
{
	GR_SCRIPT_OFF = 0,  /* no script, or already finished: leave the command alone */
	GR_SCRIPT_CMD = 1,  /* *out holds the command to inject */
	GR_SCRIPT_DONE = 2  /* the script just ran out: the caller should quit */
};

static struct
{
	int        state;   /* 0 unchecked, 1 off, 2 running, 3 finished */
	gr_cmd_t  *cmds;
	int        count;
	int        pos;
	gr_start_t start;
	char       path[1024];
} gr_script;

static void GR_ScriptFail( const char *what, int line )
{
	fprintf( stderr, "goldrust-inject: %s (script %s, line %d)\n", what, gr_script.path, line );
	fflush( stderr );
	/* The script was requested explicitly. Running the game without it would
	   record a trace that looks valid and is not, so stop instead. */
	exit( 2 );
}

static void GR_ScriptLoad( void )
{
	const char *path = getenv( "GOLDRUST_ORACLE_SCRIPT" );
	FILE *file;
	char line[512];
	int number = 0, capacity = 0, seen_header = 0;

	if( !path || !*path )
	{
		gr_script.state = 1;
		return;
	}

	strncpy( gr_script.path, path, sizeof( gr_script.path ) - 1 );
	file = fopen( path, "r" );
	if( !file )
		GR_ScriptFail( "cannot open the script", 0 );

	if( !fgets( line, sizeof( line ), file ) || strncmp( line, "# goldrust-script v1", 20 ) != 0 )
		GR_ScriptFail( "not a goldrust-script v1 file", 1 );
	number = 1;

	while( fgets( line, sizeof( line ), file ) )
	{
		number++;
		if( line[0] == '\r' || line[0] == '\n' )
			continue;

		if( line[0] == '#' )
		{
			float x, y, z;
			if( sscanf( line, "# origin=%f %f %f", &x, &y, &z ) == 3 )
			{
				gr_script.start.has_origin = 1;
				gr_script.start.origin[0] = x;
				gr_script.start.origin[1] = y;
				gr_script.start.origin[2] = z;
			}
			else if( sscanf( line, "# origin_dz=%f", &x ) == 1 )
			{
				gr_script.start.has_dz = x != 0.0f;
				gr_script.start.dz = x;
			}
			continue;
		}

		if( !seen_header )
		{
			if( strncmp( line, GR_SCRIPT_HEADER, strlen( GR_SCRIPT_HEADER ) ) != 0 )
				GR_ScriptFail( "unexpected column header", number );
			seen_header = 1;
			continue;
		}

		{
			gr_cmd_t cmd;
			int tick;
			if( sscanf( line, "%d,%d,%d,%f,%f,%f,%f,%f,%f,%d", &tick, &cmd.msec, &cmd.buttons,
				&cmd.forward, &cmd.side, &cmd.up, &cmd.angles[0], &cmd.angles[1], &cmd.angles[2],
				&cmd.autojump ) != 10 )
				GR_ScriptFail( "malformed command row", number );
			if( tick != gr_script.count )
				GR_ScriptFail( "ticks must be consecutive from 0", number );
			if( cmd.msec < 1 || cmd.msec > GR_INJECT_MAX_MSEC )
				GR_ScriptFail( "msec must be in 1..50 (the server splits longer commands)", number );

			if( gr_script.count == capacity )
			{
				capacity = capacity ? capacity * 2 : 256;
				gr_script.cmds = (gr_cmd_t *)realloc( gr_script.cmds, sizeof( gr_cmd_t ) * capacity );
				if( !gr_script.cmds )
					GR_ScriptFail( "out of memory", number );
			}
			gr_script.cmds[gr_script.count++] = cmd;
		}
	}
	fclose( file );

	if( !seen_header || gr_script.count == 0 )
		GR_ScriptFail( "the script has no commands", number );

	gr_script.state = 2;
	fprintf( stderr, "goldrust-inject: %d scripted commands from %s\n", gr_script.count, gr_script.path );
	fflush( stderr );
}

static void GR_ScriptWriteDone( void )
{
	char done[1100];
	FILE *file;

	snprintf( done, sizeof( done ), "%s.done", gr_script.path );
	file = fopen( done, "w" );
	if( file )
	{
		fprintf( file, "commands=%d\n", gr_script.count );
		fclose( file );
	}
}

/* Next scripted command. `*first` is set on the first command only, together
   with the start rule in `*start`. */
static int GR_ScriptNext( gr_cmd_t *out, gr_start_t *start, int *first )
{
	if( gr_script.state == 0 )
		GR_ScriptLoad();
	if( gr_script.state != 2 )
		return GR_SCRIPT_OFF;

	if( gr_script.pos >= gr_script.count )
	{
		gr_script.state = 3;
		GR_ScriptWriteDone();
		return GR_SCRIPT_DONE;
	}

	*first = gr_script.pos == 0;
	if( *first )
		*start = gr_script.start;
	*out = gr_script.cmds[gr_script.pos++];
	return GR_SCRIPT_CMD;
}

/* Overwrite a server-side usercmd with a scripted command. `on_ground` is
   non-zero when the player stood on the ground after the previous tick; it
   gates the `autojump` (bunny hop) column. */
static void GR_ApplyScriptCmd( const gr_cmd_t *scripted, struct usercmd_s *target, int on_ground )
{
	target->msec = (byte)scripted->msec;
	target->buttons = (unsigned short)scripted->buttons;
	if( scripted->autojump && on_ground )
		target->buttons |= IN_JUMP;
	target->forwardmove = scripted->forward;
	target->sidemove = scripted->side;
	target->upmove = scripted->up;
	target->viewangles[0] = scripted->angles[0];
	target->viewangles[1] = scripted->angles[1];
	target->viewangles[2] = scripted->angles[2];
	target->impulse = 0;
	target->weaponselect = 0;
}

#endif /* GOLDRUST_INJECT_H */
