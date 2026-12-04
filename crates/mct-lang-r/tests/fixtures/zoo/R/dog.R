source("animal.R")

Dog <- R6::R6Class("Dog",
  inherit = Animal,
  public = list(
    speak = function() {
      super$speak()
      self$bark(2)
    },
    bark = function(times) {
      strrep("woof ", times)
    }
  )
)

Walker <- setRefClass("Walker",
  fields = list(steps = "numeric"),
  methods = list(walk = function() {
    steps <<- steps + 1
  })
)

Pup <- setRefClass("Pup",
  contains = "Walker",
  methods = list(walk = function() {
    callSuper()
    invisible(.self)
  })
)
