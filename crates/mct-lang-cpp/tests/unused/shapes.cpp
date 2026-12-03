#include <vector>

namespace geo {

class Shape {
public:
    virtual ~Shape() = default;
    virtual double area() const = 0;
};

class Square : public Shape {
public:
    explicit Square(double side) : side_(side) {}
    double area() const override { return side_ * side_; }
private:
    double side_;
};

class UnusedShape : public Shape {
public:
    double area() const override { return 0; }
};

struct Point { int x; int y; };

struct UnusedPoint { int z; };

enum class Mode { On, Off };

enum class UnusedMode { Up };

using Meters = double;

using UnusedAlias = int;

template <typename T>
T twice(T value) { return value + value; }

template <typename T>
T unused_template(T value) { return value; }

Mode current_mode() { return Mode::On; }

int on_event(int code) { return code; }

int (*handler)(int) = on_event;

static int helper(int n) { return n + 1; }

int used_helper(int n) { return helper(n); }

void unused_function() {}

double total(const std::vector<Square>& shapes, Point origin, Meters scale) {
    double sum = origin.x * scale;
    for (const auto& s : shapes) sum += s.area();
    return twice(sum);
}

}  // namespace geo
