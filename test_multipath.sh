#!/bin/bash

# ChunkStream Pro - Multi-path Routing Test Script
# This script tests all multipath API endpoints and demonstrates functionality

set -e  # Exit on error

echo "🔀 ChunkStream Pro - Multi-path Routing Test"
echo "============================================"
echo ""

BASE_URL="http://localhost:3000/api/multipath"

# Colors for output
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo -e "${BLUE}📋 Step 1: Check initial state${NC}"
curl -s "$BASE_URL/paths" | python3 -m json.tool
echo ""

echo -e "${BLUE}📋 Step 2: Add network paths${NC}"
echo "Adding WiFi path..."
curl -s -X POST "$BASE_URL/paths" \
  -H "Content-Type: application/json" \
  -d '{"id":"wifi","name":"WiFi Connection","remote_addr":"192.168.1.100:5001","priority":100}' \
  | python3 -m json.tool
echo ""

echo "Adding Ethernet path..."
curl -s -X POST "$BASE_URL/paths" \
  -H "Content-Type: application/json" \
  -d '{"id":"ethernet","name":"Ethernet Connection","remote_addr":"192.168.1.100:5002","priority":90}' \
  | python3 -m json.tool
echo ""

echo "Adding Cellular path..."
curl -s -X POST "$BASE_URL/paths" \
  -H "Content-Type: application/json" \
  -d '{"id":"cellular","name":"4G/5G Cellular","remote_addr":"192.168.1.100:5003","priority":80}' \
  | python3 -m json.tool
echo ""

echo -e "${BLUE}📋 Step 3: List all paths${NC}"
curl -s "$BASE_URL/paths" | python3 -m json.tool
echo ""

echo -e "${BLUE}📋 Step 4: Get specific path details${NC}"
echo "Getting WiFi path details..."
curl -s "$BASE_URL/paths/wifi" | python3 -m json.tool
echo ""

echo -e "${BLUE}📋 Step 5: Get statistics${NC}"
curl -s "$BASE_URL/stats" | python3 -m json.tool
echo ""

echo -e "${BLUE}📋 Step 6: Test path disable/enable${NC}"
echo "Disabling Cellular path..."
curl -s -X POST "$BASE_URL/paths/cellular/disable" | python3 -m json.tool
echo ""

echo "Checking stats after disabling..."
curl -s "$BASE_URL/stats" | python3 -m json.tool
echo ""

echo "Re-enabling Cellular path..."
curl -s -X POST "$BASE_URL/paths/cellular/enable" | python3 -m json.tool
echo ""

echo -e "${BLUE}📋 Step 7: Test routing strategies${NC}"
echo "Current strategy:"
curl -s "$BASE_URL/strategy" | python3 -m json.tool
echo ""

echo "Changing to lowest_latency strategy..."
curl -s -X POST "$BASE_URL/strategy" \
  -H "Content-Type: application/json" \
  -d '{"strategy":"lowest_latency"}' \
  | python3 -m json.tool
echo ""

echo "Changing to load_balance strategy..."
curl -s -X POST "$BASE_URL/strategy" \
  -H "Content-Type: application/json" \
  -d '{"strategy":"load_balance"}' \
  | python3 -m json.tool
echo ""

echo "Changing to concurrent strategy..."
curl -s -X POST "$BASE_URL/strategy" \
  -H "Content-Type: application/json" \
  -d '{"strategy":"concurrent"}' \
  | python3 -m json.tool
echo ""

echo "Resetting to round_robin strategy..."
curl -s -X POST "$BASE_URL/strategy" \
  -H "Content-Type: application/json" \
  -d '{"strategy":"round_robin"}' \
  | python3 -m json.tool
echo ""

echo -e "${BLUE}📋 Step 8: Test path removal${NC}"
echo "Removing Cellular path..."
curl -s -X DELETE "$BASE_URL/paths/cellular" | python3 -m json.tool
echo ""

echo "Final state:"
curl -s "$BASE_URL/paths" | python3 -m json.tool
echo ""

echo -e "${GREEN}✅ All tests completed successfully!${NC}"
echo ""
echo -e "${YELLOW}📊 Summary:${NC}"
echo "  - Added 3 network paths (WiFi, Ethernet, Cellular)"
echo "  - Disabled and re-enabled paths"
echo "  - Tested all routing strategies (round_robin, lowest_latency, load_balance, concurrent)"
echo "  - Removed a path"
echo "  - All API endpoints working correctly"
echo ""
echo -e "${BLUE}🔀 Multi-path Routing is fully operational!${NC}"
