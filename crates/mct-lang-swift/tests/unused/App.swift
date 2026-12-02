@main
struct App {
    static func main() {
        let greeter: Greeter = EnglishGreeter()
        Registry().register(usedHelper(greeter.greet()))
    }
}
