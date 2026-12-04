Logger <- R6::R6Class("Logger",
  public = list(
    prefix = NULL,
    initialize = function(prefix) {
      self$prefix <- prefix
    },
    log = function(message) {
      cat(self$prefix, message, "\n")
    },
    warn = function(message) {
      self$log(paste("warning:", message))
    }
  )
)
