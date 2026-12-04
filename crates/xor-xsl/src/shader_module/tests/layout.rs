//! 真正公共编译链回归；CPU正确性不等于双API执行、物理共享内存或性能验收。
mod attributes;
mod normalization;
mod portable;
use super::*;
