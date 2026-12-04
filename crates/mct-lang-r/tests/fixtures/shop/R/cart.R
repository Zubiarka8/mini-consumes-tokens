source("R/logger.R")

Cart <- R6::R6Class("Cart",
  public = list(
    logger = NULL,
    items = NULL,
    initialize = function(logger) {
      self$logger <- logger
      self$items <- character()
    },
    add = function(item) {
      self$items <- c(self$items, item)
      self$logger$log(paste("added", item))
    },
    remove = function(item) {
      self$items <- setdiff(self$items, item)
      self$logger$log(paste("removed", item))
    }
  )
)
