#!/bin/bash

cd /home/pi/WiSUN-SmartMeter/
printf "\nRunning WiSUN smart-meter application...\n"
exec /home/pi/WiSUN-SmartMeter/target/release/WiSUN-SmartMeter
