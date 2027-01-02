#pragma once
// Places and turns: from the simulation and from our models to Unreal. Plain C++, so that
// it is tested without the engine (unreal/Make/test_make.py).
//
// Unreal here: X north, Y east, Z up, centimetres, from the middle of the map.
// Simulation:  x east, y up, z north, millimetres; turns clockwise from north. They are those of a small builder: in a
//              world with a scale so many of them are one millimetre of the land, and only here they become Unreal's.
// Models:      x east, y up, z south, metres (glTF).
#include <cmath>
#include <cstdint>

namespace FFPlace
{
	struct Cm { double X, Y, Z; };

	/// FfFrame.scale of the running game. Only UFFLinkSubsystem writes it, before anybody hears of a picture.
#ifdef FFLINK_API
	extern FFLINK_API double WorldScale;
#else
	inline double WorldScale = 1.0;
#endif
	inline double Scale() { return WorldScale; }

	/// Places and lengths of the simulation: all there is in FfFrame and FfHands.
	inline Cm FromMillimetres(double x, double y, double z) { return {z / 10.0 / Scale(), x / 10.0 / Scale(), y / 10.0 / Scale()}; }
	inline Cm FromMetres(double x, double y, double z) { return {z * 100.0 / Scale(), x * 100.0 / Scale(), y * 100.0 / Scale()}; }
	/// What is told in millimetres or metres of the land: ff_land, ff_tile and our own files about the land.
	inline Cm FromLandMillimetres(double x, double y, double z) { return {z / 10.0, x / 10.0, y / 10.0}; }
	inline Cm FromLand(double x, double y, double z) { return {z * 100.0, x * 100.0, y * 100.0}; }
	/// The other way: centimetres here to millimetres of the simulation, as ff_height wants them.
	inline int32_t Steps(double Centimetres) { return int32_t(std::llround(Centimetres * 10.0 * Scale())); }
	/// The same in metres, as in FfPoint.
	inline double Metres(double Centimetres) { return Centimetres / 100.0 * Scale(); }
	/// How large the model of anything built is drawn, and whoever is small.
	inline double Built() { return 1.0 / Scale(); }
	inline Cm FromModel(double x, double y, double z) { return {-z * 100.0, x * 100.0, y * 100.0}; }

	/// The forge yard's middle.
	inline Cm Yard() { return FromLandMillimetres(1769600, 114000, 2040000); }

	/// 1/65536 of a turn to degrees of yaw, and back.
	inline double Yaw(uint32_t Turn) { return (Turn & 0xffff) * (360.0 / 65536.0); }
	inline uint32_t Turn(double Yaw) { return uint32_t(int64_t(std::llround(Yaw * (65536.0 / 360.0))) & 0xffff); }

	/// The axis and sign for something that turns around the x or z axis of its model.
	struct Spin { Cm Axis; double Sign; };
	inline Spin FromModelAxis(char Axis)
	{
		return Axis == 'x' ? Spin{{0, 1, 0}, -1.0} : Axis == 'z' ? Spin{{1, 0, 0}, 1.0} : Spin{{0, 0, 1}, -1.0};
	}
}
