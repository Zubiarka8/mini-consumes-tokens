from flask import Flask

from lib import Mode, Square, used_helper

app = Flask(__name__)


@app.route("/area")
def area_view():
    return str(Square(2).area())


@app.get("/count")
def count_view():
    return str(used_helper(1))


def main() -> None:
    print(Mode.ON)
    app.run()


if __name__ == "__main__":
    main()
