// How a corner of a machine, belt or good moves. Texture coordinates 3 to 6 say how its part turns,
// see bake.py. Gives the place it moves to, in the model, in centimetres; `Turn` is the rotation
// of its part, for the normal, and `Slide` how far its picture runs.
//
// P place in the model, A to D the coordinates 3 to 6, E coordinate 7: when its piece comes while the machine builds
// itself, in seconds, and a number by chance (0 to 1), I the four numbers of the copy, Time the
// factory's clock, What 0 machine, 1 belt, 2 good, 3 horse or cart.
//
// Kind 5 follows a row of Moves, the picture moves.png: four neighbouring points for a step, each with two
// numbers of 16 bits: place in metres, stretch, turn. bake.py writes it.
//
// Phases count 24 turns of the drive shaft, for belts 4 m of travel. See crates/drawing.
Turn = float4(0, 0, 0, 1);
Slide = 0.0;
bool bMover = What > 2.5;
if (What > 1.5 && !bMover)
{
    return P;
}
bool bBelt = What > 0.5 && !bMover;
// A machine tells more in its third number: 16 times what its arm says (Sign in crates/drawing, 0 while nobody told),
// its state, and in the fraction how full it is. From here on I.z is only the state.
int Says = 0;
float Full = saturate(I.x);
if (!bBelt && !bMover)
{
    Says = (int)floor(I.z / 16.0);
    I.z -= 16.0 * Says;
    float Part = frac(I.z);
    // What doesn't turn has it in place of its phase. What turns and never told stands at half.
    Full = Part > 0.005 ? saturate((Part - 0.01) / 0.47) : I.y == 0.0 ? Full : 0.5;
    I.z = floor(I.z);
}
// Below -1 the fourth number says when the machine began to build itself: its pieces fall into place, from the ground
// up. One that isn't there yet shrinks to a point.
float Lands = 1.0;
if (What < 0.5 && I.w < -1.5)
{
    Lands = saturate((fmod(Time + I.w + 2.0 + 4096.0, 4096.0) - E.x - 0.2 * E.y) / 0.45);
    if (Lands <= 0.0)
    {
        return float3(0.0, 0.0, 0.0);
    }
    Lands = 1.0 - (1.0 - Lands) * (1.0 - Lands) * (1.0 - Lands);
}
float3 To = P;
float3 Pivot = float3(A.x, A.y, B.x) * 100.0;
float3 Axis = float3(C.x, C.y, D.x);
int Code = (int)floor(B.y + 0.0005);
int Kind = Code & 31;
float Ahead = max(0.0, B.y - Code);
// Seconds since the state began. -1 is so long ago that everything has come to its end.
float Since = I.w < 0.0 ? 2048.0 + Time : fmod(Time - I.w + 4096.0, 4096.0);
int Among = (Code >> 5) & 255;
if (Among != 0 && !bBelt && !bMover)
{
    // States of its own are 4 and more; without one a thing shows its usual state, the first.
    int Now = (int)round(max(I.z, 4.0)) - 4;
    if (((Among >> Now) & 1) == 0)
    {
        return Pivot;
    }
}
float Cycle = frac(I.x + I.y * Time);
float Awake = 1.0;
if (!bBelt && !bMover)
{
    // Down like something heavy that comes to rest, up like something that is wound.
    Awake = I.z > 3.5 ? 1.0 : I.z > 0.5 ? exp(-1.6 * Since) * (1.0 + 1.6 * Since) : smoothstep(0.0, 1.8, Since);
}
float Turns = 24.0 * Cycle * D.y;
if ((Code & 8192) != 0)
{
    Turns = Since * D.y;
    // The last of the 1024 steps of a table.
    Turns = (Code & 16384) != 0 ? min(Turns, 1023.0 / 1024.0) : Turns;
}
// Between rest and its highest point: raised slowly, it falls by its own weight, and lies still for
// a moment.
float Moment = frac(Turns + Ahead);
float Fall = saturate((Moment - 0.68) / 0.16);
// At a start the wheels go round first, and what they lift or drive follows them.
float Follows = !bBelt && !bMover && I.z <= 0.5 ? smoothstep(0.6, 2.4, Since) : Awake;
float Stroke = (Moment < 0.68 ? smoothstep(0.0, 0.68, Moment) : 1.0 - Fall * Fall) * Follows;
float Reach = 1.0;
float Angle = 0.0;
bool bTurns = true;
if (Kind == 1)
{
    Angle = 6.2831853 * frac(Turns);
}
else if (Kind == 2)
{
    Reach = max(length(Axis), 0.0001);
    Angle = Reach * Stroke;
}
else if (Kind == 4)
{
    // Read by its place and by how it moves, so that nobody depends on colour. Up and still: it works. Level and
    // still: nobody needs it. Level and nodding: it is hungry. Down and still: it is full. It hangs limp without
    // power, and jerks there when its pin is broken. Half up and trembling: too little power. It waves when somebody
    // must choose. Folded away: switched off.
    float Beat = 6.2831853 * Time;
    Angle = Says == 0 ? (I.z < 0.5 ? 0.9 : I.z < 1.5 ? 0.0 : -0.7)
          : Says == 1 ? 0.9
          : Says == 2 ? 0.0
          : Says == 3 ? -0.35 * max(0.0, sin(Beat * 0.5))
          : Says == 4 ? -0.7
          : Says == 7 ? -1.1 + 0.3 * sin(Beat * 2.5) * step(0.5, frac(Time * 0.5))
          : Says == 8 ? 0.6 * sin(Beat * 0.75)
          : Says == 9 ? 0.45 + 0.07 * sin(Beat * 4.0)
          : -1.4;
    // Its picture repeats, so whole numbers don't show; they tell the colour what the arm says, see `painted`.
    Slide = dot(Axis, Axis) > 0.0 ? 8.0 + Says : 0.0;
}
else if (Kind == 10 || Kind == 11)
{
    // A leaf. I.z is 4 when it stands open, 5 when it is shut and more when it is held up otherwise, such as
    // wedged. What has no door says something else.
    // Heavy: slow to begin. A gate is wound up and falls by its own weight.
    float Way = Kind == 10 ? smoothstep(0.0, 1.0, pow(saturate(Since / 0.45), 1.3)) : saturate(Since / 1.1);
    float Down = saturate(Since / 0.7);
    float Opened = I.z > 5.5 ? 0.0 : I.z > 4.5 ? 1.0 - (Kind == 10 ? Way : Down * Down) : I.z > 3.5 ? smoothstep(0.0, 1.0, Way) : 0.0;
    Reach = max(length(Axis), 0.0001);
    Angle = Reach * Opened;
    if (Kind == 11)
    {
        To += Axis * 100.0 * Opened;
        bTurns = false;
    }
}
else if (Kind == 12)
{
    // A pointer that shows how full a store is, which such a thing has in place of its phase.
    Reach = max(length(Axis), 0.0001);
    Angle = Reach * Full;
}
else if (Kind == 13)
{
    To += Axis * 100.0 * Full;
    bTurns = false;
}
else if (Kind == 7)
{
    Angle = 6.2831853 * frac(Cycle * D.y);
}
else if (Kind == 8)
{
    // A leg: small steps at a walk, wide ones at a gallop, and none when it stands.
    Reach = max(length(Axis), 0.0001);
    Angle = Reach * (0.6 * saturate(I.z) + 0.4 * saturate(I.z - 1.0)) * sin(6.2831853 * frac(Cycle + Ahead));
}
else
{
    bTurns = false;
}
if (Kind == 9 && I.z < 0.5)
{
    // The cloth over a load, when there is none.
    To = Pivot;
}
if (Kind == 5)
{
    // Once for how the part stood when it was written, once for now.
    float4 At[2], By[2];
    int Row = (int)round(C.x);
    for (int n = 0; n < 2; n++)
    {
        // The rows of a belt count lengths of 4 m that it has run.
        float Step = frac(C.y + (n == 0 ? 0.0 : bBelt ? Cycle * D.y : Turns)) * 1024.0;
        float4 AtOf[2], ByOf[2];
        for (int m = 0; m < 2; m++)
        {
            int Start = (((int)Step + m) & 1023) * 4;
            float4 Two = round(Moves.Load(int3(Start, Row, 0)) * 255.0);
            float4 More = round(Moves.Load(int3(Start + 1, Row, 0)) * 255.0);
            AtOf[m] = float4(Two.x * 256.0 + Two.y, Two.z * 256.0 + Two.w, More.x * 256.0 + More.y, More.z * 256.0 + More.w);
            Two = round(Moves.Load(int3(Start + 2, Row, 0)) * 255.0);
            More = round(Moves.Load(int3(Start + 3, Row, 0)) * 255.0);
            ByOf[m] = float4(Two.x * 256.0 + Two.y, Two.z * 256.0 + Two.w, More.x * 256.0 + More.y, More.z * 256.0 + More.w);
            AtOf[m] = (AtOf[m] - 32768.0) / 1024.0;
            ByOf[m] = (ByOf[m] - 32768.0) / 32767.0;
        }
        // Where a table begins again, its part may be somewhere else, and must not fly there.
        float Between = distance(AtOf[0].xyz, AtOf[1].xyz) > 0.05 ? 0.0 : frac(Step);
        At[n] = lerp(AtOf[0], AtOf[1], Between);
        By[n] = normalize(lerp(ByOf[0], dot(ByOf[0], ByOf[1]) < 0.0 ? -ByOf[1] : ByOf[1], Between));
    }
    // Seen from the part itself, whose own up may be stretched.
    float4 Back = float4(-By[0].xyz, By[0].w);
    float3 Own = P * 0.01 - At[0].xyz;
    Own += 2.0 * cross(Back.xyz, cross(Back.xyz, Own) + Back.w * Own);
    Own.z *= At[1].w;
    Own += 2.0 * cross(By[1].xyz, cross(By[1].xyz, Own) + By[1].w * Own);
    To = (At[1].xyz + Own) * 100.0;
    // The normal wants the turn from then to now.
    Turn = float4(By[1].w * Back.xyz + Back.w * By[1].xyz + cross(By[1].xyz, Back.xyz), By[1].w * Back.w - dot(By[1].xyz, Back.xyz));
}
if (Kind == 3)
{
    To += Axis * 100.0 * Stroke;
}
if (Kind == 6)
{
    Slide = -Cycle * D.y;
}
if (bTurns)
{
    float HalfSin, HalfCos;
    sincos(Angle * 0.5, HalfSin, HalfCos);
    Turn = float4(Axis / Reach * HalfSin, HalfCos);
    float3 From = To - Pivot;
    From += 2.0 * cross(Turn.xyz, cross(Turn.xyz, From) + Turn.w * From);
    // A signal without an axis is only there while the machine runs, such as falling water.
    bool bGone = Kind == 4 && (dot(Axis, Axis) < 0.01 ? I.z > 0.5 : Says == 6 || (Says == 0 && I.z > 2.5));
    To = Pivot + (bGone ? 0.0 : From);
}
if (bBelt)
{
    // Pieces in a bend are cut slanted, so that they meet without a gap.
    To.x += To.y * lerp(I.z, I.w, saturate(P.x * 0.01));
}
else if (bMover)
{
    if (I.w > 0.0)
    {
        // A horse that lies down goes onto its side.
        float HalfSin, HalfCos;
        sincos(0.72 * I.w, HalfSin, HalfCos);
        Turn = float4(HalfSin, 0.0, 0.0, HalfCos);
        To += 2.0 * cross(Turn.xyz, cross(Turn.xyz, To) + Turn.w * To);
        To.z += 28.0 * I.w;
    }
}
else
{
    // Everything above the openings gives way a little, so belts and shafts still fit.
    float High = smoothstep(190.0, 500.0, To.z);
    To += float3(0.0, 10.0 * High, -15.0) * High * (1.0 - Awake);
    To += float3(cos(E.y * 39.0) * 35.0, sin(E.y * 39.0) * 35.0, 50.0 + 60.0 * E.y) * (1.0 - Lands);
}
return To;
