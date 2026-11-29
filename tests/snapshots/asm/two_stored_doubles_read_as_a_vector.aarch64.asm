
two_stored_doubles_read_as_a_vector.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<build>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x3f0
               	stp	d8, d9, [sp]
               	stp	d10, d11, [sp, #0x10]
               	stp	d12, d13, [sp, #0x20]
               	stp	d14, d15, [sp, #0x30]
               	fmov	d0, #1.00000000
               	ldr	d16, [x0]
               	str	d16, [sp, #0xd0]
               	ldr	d16, [x0, #0x8]
               	str	d16, [sp, #0xc8]
               	ldr	d1, [x0, #0x10]
               	ldr	d16, [x0, #0x18]
               	str	d16, [sp, #0xc0]
               	ldr	d16, [x0, #0x20]
               	str	d16, [sp, #0xb8]
               	ldr	d16, [x0, #0x28]
               	str	d16, [sp, #0xb0]
               	ldr	d16, [x0, #0x30]
               	str	d16, [sp, #0xa8]
               	ldr	d16, [x0, #0x38]
               	str	d16, [sp, #0xa0]
               	ldr	d16, [x0, #0x40]
               	str	d16, [sp, #0x98]
               	ldr	d16, [x0, #0x48]
               	str	d16, [sp, #0x90]
               	ldr	d16, [x0, #0x50]
               	str	d16, [sp, #0x88]
               	ldr	d16, [x0, #0x58]
               	str	d16, [sp, #0x80]
               	ldr	d16, [x0, #0x60]
               	str	d16, [sp, #0x78]
               	ldr	d16, [x0, #0x68]
               	str	d16, [sp, #0x70]
               	ldr	d16, [x0, #0x70]
               	str	d16, [sp, #0x68]
               	ldr	d2, [x0, #0x78]
               	ldr	d3, [x0, #0x80]
               	ldr	d4, [x0, #0x88]
               	ldr	d5, [x0, #0x90]
               	ldr	d6, [x0, #0x98]
               	ldr	d7, [x0, #0xa0]
               	ldr	d19, [x0, #0xa8]
               	ldr	d20, [x0, #0xb0]
               	ldr	d21, [x0, #0xb8]
               	ldr	d22, [x0, #0xc0]
               	ldr	d23, [x0, #0xc8]
               	ldr	d24, [x0, #0xd0]
               	ldr	d25, [x0, #0xd8]
               	ldr	d26, [x0, #0xe0]
               	ldr	d27, [x0, #0xe8]
               	ldr	d28, [x0, #0xf0]
               	ldr	d29, [x0, #0xf8]
               	ldr	d30, [x0, #0x100]
               	ldr	d31, [x0, #0x108]
               	ldr	d8, [x0, #0x110]
               	ldr	d9, [x0, #0x118]
               	ldr	d10, [x0, #0x120]
               	ldr	d11, [x0, #0x128]
               	ldr	d12, [x0, #0x130]
               	ldr	d13, [x0, #0x138]
               	ldr	d14, [x0, #0x140]
               	ldr	d15, [x0, #0x148]
               	ldr	d16, [x0, #0x150]
               	str	d16, [sp, #0x3e8]
               	ldr	d16, [x0, #0x158]
               	str	d16, [sp, #0x3e0]
               	ldr	d16, [x0, #0x160]
               	str	d16, [sp, #0x3d8]
               	ldr	d16, [x0, #0x168]
               	str	d16, [sp, #0x3d0]
               	ldr	d16, [x0, #0x170]
               	str	d16, [sp, #0x3c8]
               	ldr	d16, [x0, #0x178]
               	str	d16, [sp, #0x3c0]
               	ldr	d16, [x0, #0x180]
               	str	d16, [sp, #0x3b8]
               	ldr	d16, [x0, #0x188]
               	str	d16, [sp, #0x3b0]
               	ldr	d16, [x0, #0x190]
               	str	d16, [sp, #0x3a8]
               	ldr	d16, [x0, #0x198]
               	str	d16, [sp, #0x3a0]
               	ldr	d16, [x0, #0x1a0]
               	str	d16, [sp, #0x398]
               	ldr	d16, [x0, #0x1a8]
               	str	d16, [sp, #0x390]
               	ldr	d16, [x0, #0x1b0]
               	str	d16, [sp, #0x388]
               	ldr	d16, [x0, #0x1b8]
               	str	d16, [sp, #0x380]
               	ldr	d16, [x0, #0x1c0]
               	str	d16, [sp, #0x378]
               	ldr	d16, [x0, #0x1c8]
               	str	d16, [sp, #0x370]
               	ldr	d16, [x0, #0x1d0]
               	str	d16, [sp, #0x368]
               	ldr	d16, [x0, #0x1d8]
               	str	d16, [sp, #0x360]
               	ldr	d16, [x0, #0x1e0]
               	str	d16, [sp, #0x358]
               	ldr	d16, [x0, #0x1e8]
               	str	d16, [sp, #0x350]
               	ldr	d16, [x0, #0x1f0]
               	str	d16, [sp, #0x348]
               	ldr	d16, [x0, #0x1f8]
               	str	d16, [sp, #0x340]
               	ldr	d16, [x0, #0x200]
               	str	d16, [sp, #0x338]
               	ldr	d16, [x0, #0x208]
               	str	d16, [sp, #0x330]
               	ldr	d16, [x0, #0x210]
               	str	d16, [sp, #0x328]
               	ldr	d16, [x0, #0x218]
               	str	d16, [sp, #0x320]
               	ldr	d16, [x0, #0x220]
               	str	d16, [sp, #0x318]
               	ldr	d16, [x0, #0x228]
               	str	d16, [sp, #0x310]
               	ldr	d16, [x0, #0x230]
               	str	d16, [sp, #0x308]
               	ldr	d16, [x0, #0x238]
               	str	d16, [sp, #0x300]
               	ldr	d16, [x0, #0x240]
               	str	d16, [sp, #0x2f8]
               	ldr	d16, [x0, #0x248]
               	str	d16, [sp, #0x2f0]
               	ldr	d16, [x0, #0x250]
               	str	d16, [sp, #0x2e8]
               	ldr	d16, [x0, #0x258]
               	str	d16, [sp, #0x2e0]
               	ldr	d16, [x0, #0x260]
               	str	d16, [sp, #0x2d8]
               	ldr	d16, [x0, #0x268]
               	str	d16, [sp, #0x2d0]
               	ldr	d16, [x0, #0x270]
               	str	d16, [sp, #0x2c8]
               	ldr	d16, [x0, #0x278]
               	str	d16, [sp, #0x2c0]
               	ldr	d16, [x0, #0x280]
               	str	d16, [sp, #0x2b8]
               	ldr	d16, [x0, #0x288]
               	str	d16, [sp, #0x2b0]
               	ldr	d16, [x0, #0x290]
               	str	d16, [sp, #0x2a8]
               	ldr	d16, [x0, #0x298]
               	str	d16, [sp, #0x2a0]
               	ldr	d16, [x0, #0x2a0]
               	str	d16, [sp, #0x298]
               	ldr	d16, [x0, #0x2a8]
               	str	d16, [sp, #0x290]
               	ldr	d16, [x0, #0x2b0]
               	str	d16, [sp, #0x288]
               	ldr	d16, [x0, #0x2b8]
               	str	d16, [sp, #0x280]
               	ldr	d16, [x0, #0x2c0]
               	str	d16, [sp, #0x278]
               	ldr	d16, [x0, #0x2c8]
               	str	d16, [sp, #0x270]
               	ldr	d16, [x0, #0x2d0]
               	str	d16, [sp, #0x268]
               	ldr	d16, [x0, #0x2d8]
               	str	d16, [sp, #0x260]
               	ldr	d16, [x0, #0x2e0]
               	str	d16, [sp, #0x258]
               	ldr	d16, [x0, #0x2e8]
               	str	d16, [sp, #0x250]
               	ldr	d16, [x0, #0x2f0]
               	str	d16, [sp, #0x248]
               	ldr	d16, [x0, #0x2f8]
               	str	d16, [sp, #0x240]
               	ldr	d16, [x0, #0x300]
               	str	d16, [sp, #0x238]
               	ldr	d16, [x0, #0x308]
               	str	d16, [sp, #0x230]
               	ldr	d16, [x0, #0x310]
               	str	d16, [sp, #0x228]
               	ldr	d16, [x0, #0x318]
               	str	d16, [sp, #0x220]
               	ldr	d16, [x0, #0x320]
               	str	d16, [sp, #0x218]
               	ldr	d16, [x0, #0x328]
               	str	d16, [sp, #0x210]
               	ldr	d16, [x0, #0x330]
               	str	d16, [sp, #0x208]
               	ldr	d16, [x0, #0x338]
               	str	d16, [sp, #0x200]
               	ldr	d16, [x0, #0x340]
               	str	d16, [sp, #0x1f8]
               	ldr	d16, [x0, #0x348]
               	str	d16, [sp, #0x1f0]
               	ldr	d16, [x0, #0x350]
               	str	d16, [sp, #0x1e8]
               	ldr	d16, [x0, #0x358]
               	str	d16, [sp, #0x1e0]
               	ldr	d16, [x0, #0x360]
               	str	d16, [sp, #0x1d8]
               	ldr	d16, [x0, #0x368]
               	str	d16, [sp, #0x1d0]
               	ldr	d16, [x0, #0x370]
               	str	d16, [sp, #0x1c8]
               	ldr	d16, [x0, #0x378]
               	str	d16, [sp, #0x1c0]
               	ldr	d16, [x0, #0x380]
               	str	d16, [sp, #0x1b8]
               	ldr	d16, [x0, #0x388]
               	str	d16, [sp, #0x1b0]
               	ldr	d16, [x0, #0x390]
               	str	d16, [sp, #0x1a8]
               	ldr	d16, [x0, #0x398]
               	str	d16, [sp, #0x1a0]
               	ldr	d16, [x0, #0x3a0]
               	str	d16, [sp, #0x198]
               	ldr	d16, [x0, #0x3a8]
               	str	d16, [sp, #0x190]
               	ldr	d16, [x0, #0x3b0]
               	str	d16, [sp, #0x188]
               	ldr	d16, [x0, #0x3b8]
               	str	d16, [sp, #0x180]
               	ldr	d16, [x0, #0x3c0]
               	str	d16, [sp, #0x178]
               	ldr	d16, [x0, #0x3c8]
               	str	d16, [sp, #0x170]
               	ldr	d16, [x0, #0x3d0]
               	str	d16, [sp, #0x168]
               	ldr	d16, [x0, #0x3d8]
               	str	d16, [sp, #0x160]
               	ldr	d16, [x0, #0x3e0]
               	str	d16, [sp, #0x158]
               	ldr	d16, [x0, #0x3e8]
               	str	d16, [sp, #0x150]
               	ldr	d16, [x0, #0x3f0]
               	str	d16, [sp, #0x148]
               	ldr	d16, [x0, #0x3f8]
               	str	d16, [sp, #0x140]
               	ldr	d16, [x0, #0x400]
               	str	d16, [sp, #0x138]
               	ldr	d16, [x0, #0x408]
               	str	d16, [sp, #0x130]
               	ldr	d16, [x0, #0x410]
               	str	d16, [sp, #0x128]
               	ldr	d16, [x0, #0x418]
               	str	d16, [sp, #0x120]
               	ldr	d16, [x0, #0x420]
               	str	d16, [sp, #0x118]
               	ldr	d16, [x0, #0x428]
               	str	d16, [sp, #0x110]
               	ldr	d16, [x0, #0x430]
               	str	d16, [sp, #0x108]
               	ldr	d16, [x0, #0x438]
               	str	d16, [sp, #0x100]
               	ldr	d16, [x0, #0x440]
               	str	d16, [sp, #0xf8]
               	ldr	d16, [x0, #0x448]
               	str	d16, [sp, #0xf0]
               	ldr	d16, [x0, #0x450]
               	str	d16, [sp, #0xe8]
               	ldr	d16, [x0, #0x458]
               	str	d16, [sp, #0xe0]
               	ldr	d16, [x0, #0x460]
               	str	d16, [sp, #0xd8]
               	str	d0, [sp, #0x50]
               	fmov	d0, #2.00000000
               	str	d0, [sp, #0x58]
               	ldr	d0, [sp, #0xc8]
               	fadd	d1, d0, d1
               	ldr	d17, [sp, #0xc0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xb8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xb0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xa8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xa0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x98]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x90]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x88]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x80]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x78]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x70]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x68]
               	fadd	d1, d1, d17
               	fadd	d1, d1, d2
               	fadd	d1, d1, d3
               	fadd	d1, d1, d4
               	fadd	d1, d1, d5
               	fadd	d1, d1, d6
               	fadd	d1, d1, d7
               	fadd	d1, d1, d19
               	fadd	d1, d1, d20
               	fadd	d1, d1, d21
               	fadd	d1, d1, d22
               	fadd	d1, d1, d23
               	fadd	d1, d1, d24
               	fadd	d1, d1, d25
               	fadd	d1, d1, d26
               	fadd	d1, d1, d27
               	fadd	d1, d1, d28
               	fadd	d1, d1, d29
               	fadd	d1, d1, d30
               	fadd	d1, d1, d31
               	fadd	d1, d1, d8
               	fadd	d1, d1, d9
               	fadd	d1, d1, d10
               	fadd	d1, d1, d11
               	fadd	d1, d1, d12
               	fadd	d1, d1, d13
               	fadd	d1, d1, d14
               	fadd	d1, d1, d15
               	ldr	d17, [sp, #0x3e8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3e0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3d8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3d0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3c8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3c0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3b8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3b0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3a8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x3a0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x398]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x390]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x388]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x380]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x378]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x370]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x368]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x360]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x358]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x350]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x348]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x340]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x338]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x330]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x328]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x320]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x318]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x310]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x308]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x300]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2f8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2f0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2e8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2e0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2d8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2d0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2c8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2c0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2b8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2b0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2a8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x2a0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x298]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x290]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x288]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x280]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x278]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x270]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x268]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x260]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x258]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x250]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x248]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x240]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x238]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x230]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x228]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x220]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x218]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x210]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x208]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x200]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1f8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1f0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1e8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1e0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1d8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1d0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1c8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1c0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1b8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1b0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1a8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x1a0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x198]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x190]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x188]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x180]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x178]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x170]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x168]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x160]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x158]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x150]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x148]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x140]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x138]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x130]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x128]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x120]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x118]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x110]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x108]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0x100]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xf8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xf0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xe8]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xe0]
               	fadd	d1, d1, d17
               	ldr	d17, [sp, #0xd8]
               	fadd	d1, d1, d17
               	ldr	d16, [sp, #0xd0]
               	mov	v16.d[1], v0.d[0]
               	mov	v0.16b, v16.16b
               	ldr	q2, [sp, #0x50]
               	fadd	v0.2d, v0.2d, v2.2d
               	mov	d2, v0.d[1]
               	fadd	d1, d2, d1
               	mov	v0.d[1], v1.d[0]
               	ldp	d14, d15, [sp, #0x30]
               	ldp	d12, d13, [sp, #0x20]
               	ldp	d10, d11, [sp, #0x10]
               	ldp	d8, d9, [sp]
               	add	sp, sp, #0x3f0
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x480
               	str	d8, [sp]
               	mov	x1, #0x0                // =0
               	fmov	d1, #0.25000000
               	sub	x2, x29, #0x468
               	mov	x0, x1
               	movi	d8, #0000000000000000
               	scvtf	d0, x0
               	fadd	d0, d0, d1
               	str	d0, [x2, x0, lsl #3]
               	cmp	x0, #0x0
               	fmov	d17, x1
               	fcsel	d0, d0, d17, ne
               	fadd	d8, d8, d0
               	add	x0, x0, #0x1
               	cmp	w0, #0x8d
               	b.lt	<addr>
               	sub	x0, x29, #0x468
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	mov	d1, v0.d[0]
               	ldr	d2, [sp, #0x18]
               	fmov	d3, #1.00000000
               	fadd	d2, d2, d3
               	fcmp	d1, d2
               	b.ne	<addr>
               	mov	d0, v0.d[1]
               	ldr	d1, [sp, #0x20]
               	fmov	d2, #2.00000000
               	fadd	d1, d1, d2
               	fadd	d1, d1, d8
               	fcmp	d0, d1
               	cset	x0, eq
               	cmp	x0, #0x0
               	cset	x0, eq
               	ldr	d8, [sp]
               	add	sp, sp, #0x480
               	ldp	x29, x30, [sp], #0x10
               	ret
