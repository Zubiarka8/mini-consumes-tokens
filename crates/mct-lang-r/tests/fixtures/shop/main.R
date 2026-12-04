source("R/cart.R")

checkout <- function(items) {
  cart <- Cart$new(Logger$new("[shop]"))
  for (item in items) {
    cart$add(item)
  }
  cart
}
