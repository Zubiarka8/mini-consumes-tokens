// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "../Animal.sol";
import "../Walkable.sol";

contract Dog is Animal, Walkable {
    constructor(string memory initial) Animal(initial) {}

    function speak() public view virtual override returns (string memory) {
        super.speak();
        return bark(2);
    }

    function bark(uint256 times) public pure returns (string memory) {
        return times > 1 ? "woof woof" : "woof";
    }

    function walk(uint256 steps) external pure returns (uint256) {
        return steps;
    }
}

contract Puppy is Dog("puppy") {
    function speak() public view override returns (string memory) {
        return bark(1);
    }
}
