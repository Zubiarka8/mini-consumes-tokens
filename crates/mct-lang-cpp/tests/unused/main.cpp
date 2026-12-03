#include <vector>

namespace geo {
class Square;
enum class Mode;
Mode current_mode();
double total(const std::vector<Square>& shapes, struct Point origin, double scale);
int used_helper(int n);
}

int main() {
    std::vector<geo::Square> shapes{geo::Square(2)};
    geo::Mode mode = geo::current_mode();
    (void)mode;
    return static_cast<int>(geo::total(shapes, {0, 0}, 1.0)) + geo::used_helper(1);
}
