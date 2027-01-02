A SERVER OF YOUR OWN THAT STAYS ON

One folder, one program. Nothing has to be installed. The world runs on while nobody plays.

START
  Windows: double-click server.cmd. Windows asks once whether the program may be reached:
           say yes for private networks.
  Linux:   ./server.sh
The first start makes settings.txt (name, port, ...), the folder world, and invitation.txt.
invitation.txt has the line that friends type in at "Join a friend". Whoever comes first
founds a team; the page "Playing together" then has a line for the others of the team.
Stop it with Ctrl+C. Change settings.txt only while it is stopped.

START BY ITSELF WITH THE COMPUTER
  Windows: right-click on_at_start.cmd, "Run as administrator".
           To undo that, the same with not_at_start.cmd.
           The network of this computer must be marked as private in the settings of Windows.
  Linux:   sudo ./on_at_start.sh         To undo that: sudo ./on_at_start.sh off
           What it says: journalctl -u factory-fighter
To stop the server then, undo it; to start it again, do it again.
Also switch off that the computer goes to sleep.

FRIENDS FROM OUTSIDE
  1. On the page of your router, pass UDP port 4020 on to this computer ("port forwarding",
     "port sharing"). Give this computer a fixed address there, too. Only UDP is needed, and
     only this one port.
  2. Look up your address as others see it, on the same page ("internet address", "WAN").
     Put it into settings.txt:  found-at = 203.0.113.7:4020
     If it changes now and then, use a name from a dynamic DNS service instead.
  3. If the router's own address begins with 10., 172.16 to 172.31, 192.168. or 100.64 to
     100.127, your provider shares one address among many homes and nobody gets in from
     outside. Ask the provider for a public address, or put all players into one private
     network (such as Tailscale) and use the address that gives.
Only people with the line can come in. Send it to nobody else.

SENDING SOMEBODY AWAY
While the server runs, make a file send_out.txt beside settings.txt with their name in it (a name a
line, exactly as they are called in the game). After a moment the server takes the file and sends
them out, and writes sent_out.txt. Their team gets a new code, without which they don't come back.
sent_out.txt names it: keep it if they were the last of their team.

A PRIVATE HOME
A world for one team that only invited people enter, also the first. It is decided when the world is made,
which is at the first start: so make settings.txt with the line private = yes before that. (Too late? Stop the
server, move the folder world away, change the line and start again.) While the server runs, make a file invite.txt beside settings.txt with a name a line,
exactly as that person is called in the game. The server takes the file and writes invited.txt with a line for
each, good once and for 72 hours. Give each line only to the person it is for.

COPIES
Once a day, when nobody plays, the world is copied to the folder copies. The newest 7 are kept.
To go back to one: stop the server (never while it runs), move the folder world away, copy the one you want in its
place and call it world. Copies hold the key of the server: give them to nobody.
A second copy on another disk is up to you.

REPORTS AND NAMES
A player who writes /report Name in the chat is noted in world/reports.txt, with the last lines of
that player's team chat. Voices are not recorded. New players can't take a name with the worst
words in it; whoever is already known keeps their name.

A NEW VERSION OF THE GAME
Stop the server, delete the folders content and maps and the program, put those of the new
version in their place, and start it. Players need the same version. If the world doesn't open
as it was, a copy is made first (copies/before-..., the newest 5 are kept). An expedition that
was going on may then end, and its players are back at home.

IF IT STOPS
It comes back by itself after a mistake. As long as nobody can play, problem.txt says why.
For a damaged world: stop the server, and start it once with  server.cmd --mend  or
./server.sh --mend . That gives up only what can't be read, after making a copy.
