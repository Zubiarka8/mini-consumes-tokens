// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

type Price is uint256;
using {addPrice as +} for Price global;

function addPrice(Price a, Price b) pure returns (Price) {
    return Price.wrap(Price.unwrap(a) + Price.unwrap(b));
}

enum State {
    Open,
    Done
}

struct Order {
    address buyer;
    State state;
}

error Denied(address who);

interface IVault {
    function deposit(uint256 amount) external payable returns (uint256 shares);
}

library Fees {
    enum Mode {
        Flat,
        Scaled
    }

    bytes32 internal constant SLOT = 0;
    uint256 internal constant RATE = 3;

    function charge(uint256 amount) internal pure returns (uint256 fee) {
        fee = amount * RATE;
    }

    function charge(uint256 amount, Mode mode) internal pure returns (uint256) {
        return mode == Mode.Flat ? RATE : charge(amount);
    }

    function read() internal view returns (uint256 value) {
        assembly {
            let extra := 1
            value := add(sload(SLOT), extra)
        }
    }
}
