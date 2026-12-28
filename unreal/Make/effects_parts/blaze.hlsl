// Burning ground under a burst flask: where a corner of one flame or ember is, in centimetres from the middle.
//
// Corner, Own, Ember, I, Right, Up, Wind, Wide, High as in flame.hlsl; Time, I as in cloud.hlsl. Mouth: how far it burns.
// Moment, Shine, Side as in flame.hlsl.
float Period = 4096.0;
float Since = fmod(Time - I.z + Period, Period);
float Start = frac(Own + I.x * 7.31);
float Gone = I.w < 0.0 ? 0.0 : saturate(fmod(Time - I.w + Period, Period) / 1.5);
float Young = 1.0 - saturate(Since / 0.5);
float Grow = 1.0 - Young * Young * Young;
float Round = Start * 97.0 + I.x * 6.2831853;
float Far = sqrt(frac(Own * 7.618 + 0.05));
float3 At = float3(cos(Round), sin(Round), 0.0) * Mouth * Far * Grow;
Side = frac(Round * 3.7) > 0.5 ? 1.0 : -1.0;
if (Ember > 0.5)
{
    float Lives = floor(Period / (1.1 + 1.1 * frac(Round * 1.7)));
    float Turn = Start + Time * Lives / Period;
    float Old = frac(Turn);
    float Dice = frac(sin(fmod(floor(Turn), 64.0) * 12.9898 + Round) * 43758.5453);
    At.xy += float2(sin(Old * 7.0 + Dice * 40.0), cos(Old * 6.0 + Dice * 30.0)) * Wide * 0.8 * Old + Wind * Old * Old * 0.5;
    At.z += High * (0.5 + 1.8 * Dice) * Old;
    Moment = 0.0;
    Shine = Grow * (1.0 - Old * Old) * (1.0 - Gone);
    return At + (Right * Corner.x + Up * Corner.y) * 1.6 * Grow;
}
Moment = frac(Start + Time * 1448.0 / Period) * 64.0;
// Higher in the middle than at the edge, and it breathes.
float Tall = High * (1.25 - 0.65 * Far) * (0.85 + 0.15 * sin(Since * 5.0 + Round)) * Grow * (1.0 - 0.8 * Gone);
Shine = (0.75 + 0.25 * sin(Since * 9.0 + Round * 2.0)) * (1.0 - Gone);
float Rises = Corner.y * 0.5 + 0.5;
At.z += Tall * (Rises - 0.08);
At.xy += Wind * 0.10 * Rises * Rises;
return At + Right * (Corner.x * Wide * (0.6 + 0.4 * Grow));
