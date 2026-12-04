// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;

import "./Ownable.sol";

contract Escrow is Ownable {
    uint256 public released;
    event Released(address to, uint256 amount);

    function release(address to, uint256 amount) external onlyOwner {
        released += amount;
        emit Released(to, amount);
        _pay(to, amount);
    }

    function _pay(address to, uint256 amount) internal {}
}
