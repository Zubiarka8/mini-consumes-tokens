// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "./contracts/Cart.sol";

contract Shop {
    function checkout() public returns (Cart) {
        Cart cart = new Cart(new Logger());
        cart.add();
        return cart;
    }
}
