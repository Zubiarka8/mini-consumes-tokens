// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Shares member names with the other files and is used by none of them.
contract Other {
    enum Kind {
        Scaled
    }

    uint256 internal constant RATE = 9;
    uint256 internal total;

    function charge(uint256 amount) public pure returns (uint256) {
        return amount;
    }

    function close() public {
        total = 0;
    }

    function encode(uint256 fee) public pure returns (uint256) {
        return fee;
    }

    function id(uint256 seed) public pure returns (uint256) {
        return seed;
    }
}
