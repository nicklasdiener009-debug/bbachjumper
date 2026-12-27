// The cloud of a burst flask: where a corner of one of its puffs is, in centimetres from the middle of the cloud.
//
// Corner, Own, Wide, Right, Up, Wind, Lives, Rise, Small, Large as in puff.hlsl. Mouth: how far the cloud reaches, of a
// copy that is not made larger. Once: 1 for a burst that goes up and is gone, 0 for a cloud that stays.
// I: its own number, nothing, when it burst, when it ended or -1. Time: the clock of those two.
// Old, Fade, Side as in puff.hlsl.
float Period = 4096.0;
float Life = Period / Lives;
float Since = fmod(Time - I.z + Period, Period);
float Start = frac(Own + I.x * 7.31);
float Turn = Start + Since / Life;
// What goes once starts almost all together.
Old = Once > 0.5 ? saturate((Since - Start * 0.12) / Life) : frac(Turn);
float Number = Once > 0.5 ? 0.0 : fmod(floor(Turn), 64.0);
float Dice = frac(sin(Number * 12.9898 + Start * 78.233) * 43758.5453);
float More = frac(Dice * 97.31);
Side = Dice > 0.5 ? 1.0 : -1.0;
// It bursts out from where the flask broke.
float Young = 1.0 - saturate(Since / 0.35);
float Grow = 1.0 - Young * Young * Young;
float Round = Start * 97.0 + I.x * 6.2831853;
float3 At = float3(cos(Round), sin(Round), 0.0) * Mouth * sqrt(frac(Own * 7.618 + 0.05)) * (0.85 + 0.3 * Old) * Grow;
float Slow = Old * (1.35 - 0.35 * Old);
At.z += (Small * 0.75 + Rise * Slow * (0.6 + 0.8 * More)) * Grow;
At.xy += Wind * Old * Old * 0.45 + float2(sin(Turn * 5.0 + Round), cos(Turn * 4.0 + Round)) * Large * 0.18 * Old;
float Gone = I.w < 0.0 ? 0.0 : saturate(fmod(Time - I.w + Period, Period) / 1.5);
float Size = lerp(Small, Large, sqrt(Old)) * (0.85 + 0.3 * More) * Wide * (0.4 + 0.6 * Grow);
if (Once > 0.5)
{
    Fade = (1.0 - Old) * (1.0 - Gone);
}
else
{
    Fade = smoothstep(0.0, 0.12, Old) * (1.0 - smoothstep(0.55, 1.0, Old)) * (1.0 - Gone);
}
return At + (Right * Corner.x + Up * Corner.y) * Size;
