Animal <- R6::R6Class("Animal",
  public = list(
    name = NULL,
    initialize = function(name) {
      self$name <- name
    },
    speak = function() {
      paste("...", self$name)
    }
  )
)
