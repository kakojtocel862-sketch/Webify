cmake_minimum_required(VERSION 3.22.1)
project(webify_node CXX)

# Native entry point for Node.js Mobile. The resulting PIE executable is
# packaged as libwebify_node.so in the APK's nativeLibraryDir so it can be
# executed with libnode.so next to it (extractNativeLibs=true).

if(NOT DEFINED NODE_INCLUDE_DIR OR NOT DEFINED NODE_LIB)
  message(FATAL_ERROR "NODE_INCLUDE_DIR and NODE_LIB are required")
endif()

add_library(node_mobile SHARED IMPORTED)
set_target_properties(node_mobile PROPERTIES
  IMPORTED_LOCATION "${NODE_LIB}"
)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_executable(webify_node main.cpp)
set_target_properties(webify_node PROPERTIES
  OUTPUT_NAME "webify_node"
  BUILD_RPATH "$ORIGIN"
  INSTALL_RPATH "$ORIGIN"
)
target_include_directories(webify_node PRIVATE "${NODE_INCLUDE_DIR}")
target_link_libraries(webify_node PRIVATE node_mobile log dl)
target_link_options(webify_node PRIVATE "-Wl,-rpath,$ORIGIN")
