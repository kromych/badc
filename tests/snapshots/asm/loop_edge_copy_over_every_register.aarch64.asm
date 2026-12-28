
loop_edge_copy_over_every_register.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<mix>:
               	stp	x20, x21, [sp, #-0x90]!
               	stp	x22, x23, [sp, #0x10]
               	stp	x24, x25, [sp, #0x20]
               	stp	x26, x27, [sp, #0x30]
               	str	x28, [sp, #0x40]
               	stp	x29, x30, [sp, #0x80]
               	add	x29, sp, #0x80
               	str	x0, [sp, #0x60]
               	str	x2, [sp, #0x68]
               	str	x1, [sp, #0x58]
               	mov	x5, x0
               	ldr	x12, [x5]
               	ldr	x4, [sp, #0x58]
               	ldr	x3, [x4]
               	eor	x24, x3, x12
               	ldr	x11, [x5, #0x8]
               	ldr	x3, [x4, #0x8]
               	eor	x23, x3, x11
               	ldr	x10, [x5, #0x10]
               	ldr	x3, [x4, #0x10]
               	eor	x22, x3, x10
               	ldr	x9, [x5, #0x18]
               	ldr	x3, [x4, #0x18]
               	eor	x21, x3, x9
               	ldr	x8, [x5, #0x20]
               	ldr	x3, [x4, #0x20]
               	eor	x20, x3, x8
               	ldr	x7, [x5, #0x28]
               	ldr	x3, [x4, #0x28]
               	eor	x1, x3, x7
               	ldr	x6, [x5, #0x30]
               	ldr	x3, [x4, #0x30]
               	eor	x15, x3, x6
               	ldr	x13, [x5, #0x38]
               	ldr	x3, [x4, #0x38]
               	eor	x14, x3, x13
               	mov	x0, #0x0                // =0
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x12, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x13, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x6, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x7, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x8, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x9, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x10, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x11, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x4, x5, x3
               	ldr	x16, [sp, #0x68]
               	ldr	x3, [x16, x0, lsl #3]
               	eor	x16, x4, x3
               	str	x16, [sp, #0x70]
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x11, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x12, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x13, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x6, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x7, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x8, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x9, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x10, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x16, x5, x3
               	str	x16, [sp, #0x78]
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x10, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x11, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x12, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x13, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x6, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x7, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x8, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x9, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x28, x5, x3
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x9, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x10, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x11, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x12, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x13, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x6, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x7, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x8, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x27, x5, x3
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x8, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x9, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x10, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x11, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x12, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x13, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x6, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x7, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x26, x5, x3
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x7, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x8, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x9, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x10, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x11, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x12, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x13, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x6, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x25, x5, x3
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x6, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x7, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x8, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x9, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x10, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x11, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x12, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x13, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x2, x5, x3
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x13, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x6, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x7, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x8, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x9, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x10, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x11, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x12, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x13, x5, x3
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x24, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x14, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x15, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x1, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x20, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x21, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x22, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x23, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	ldr	x17, [sp, #0x70]
               	eor	x12, x3, x17
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x23, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x24, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x14, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x15, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x1, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x20, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x21, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x22, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	ldr	x17, [sp, #0x78]
               	eor	x11, x3, x17
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x22, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x23, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x24, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x14, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x15, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x1, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x20, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x21, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	eor	x10, x3, x28
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x21, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x22, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x23, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x24, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x14, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x15, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x1, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x20, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	eor	x9, x3, x27
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x20, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x21, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x22, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x23, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x24, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x14, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x15, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x1, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	eor	x8, x3, x26
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x1, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x20, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x21, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x22, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x23, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x24, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x14, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x15, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	eor	x7, x3, x25
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x15, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x1, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x20, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x21, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x22, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x23, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x24, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x14, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	eor	x6, x3, x2
               	adrp	x4, <addr>
               	add	x4, x4, <lo12>
               	lsr	x3, x14, #56
               	ldr	x5, [x4, x3, lsl #3]
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x800
               	ubfx	x3, x15, #48, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x1, lsl #12   // =0x1000
               	ubfx	x3, x1, #40, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x1800            // =6144
               	add	x4, x3, x17
               	ubfx	x3, x20, #32, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x2, lsl #12   // =0x2000
               	ubfx	x3, x21, #24, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x2800            // =10240
               	add	x4, x3, x17
               	ubfx	x3, x22, #16, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	add	x4, x3, #0x3, lsl #12   // =0x3000
               	ubfx	x3, x23, #8, #8
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x5, x5, x3
               	adrp	x3, <addr>
               	add	x3, x3, <lo12>
               	mov	x17, #0x3800            // =14336
               	add	x4, x3, x17
               	and	x3, x24, #0xff
               	ldr	x3, [x4, x3, lsl #3]
               	eor	x3, x5, x3
               	eor	x14, x3, x13
               	add	x0, x0, #0x1
               	mov	x24, x12
               	mov	x23, x11
               	mov	x22, x10
               	mov	x21, x9
               	mov	x9, x27
               	mov	x10, x28
               	ldr	x11, [sp, #0x78]
               	ldr	x12, [sp, #0x70]
               	mov	x15, x6
               	mov	x1, x7
               	mov	x20, x8
               	mov	x6, x2
               	mov	x8, x26
               	mov	x7, x25
               	cmp	w0, #0xa
               	b.lt	<addr>
               	ldr	x2, [sp, #0x60]
               	ldr	x4, [x2]
               	ldr	x3, [sp, #0x58]
               	ldr	x0, [x3]
               	eor	x0, x24, x0
               	eor	x0, x4, x0
               	str	x0, [x2]
               	ldr	x4, [x2, #0x8]
               	ldr	x0, [x3, #0x8]
               	eor	x0, x23, x0
               	eor	x0, x4, x0
               	str	x0, [x2, #0x8]
               	ldr	x4, [x2, #0x10]
               	ldr	x0, [x3, #0x10]
               	eor	x0, x22, x0
               	eor	x0, x4, x0
               	str	x0, [x2, #0x10]
               	ldr	x4, [x2, #0x18]
               	ldr	x0, [x3, #0x18]
               	eor	x0, x21, x0
               	eor	x0, x4, x0
               	str	x0, [x2, #0x18]
               	ldr	x4, [x2, #0x20]
               	ldr	x0, [x3, #0x20]
               	eor	x0, x20, x0
               	eor	x0, x4, x0
               	str	x0, [x2, #0x20]
               	ldr	x4, [x2, #0x28]
               	ldr	x0, [x3, #0x28]
               	eor	x0, x1, x0
               	eor	x0, x4, x0
               	str	x0, [x2, #0x28]
               	ldr	x1, [x2, #0x30]
               	ldr	x0, [x3, #0x30]
               	eor	x0, x15, x0
               	eor	x0, x1, x0
               	str	x0, [x2, #0x30]
               	ldr	x1, [x2, #0x38]
               	ldr	x0, [x3, #0x38]
               	eor	x0, x14, x0
               	eor	x0, x1, x0
               	str	x0, [x2, #0x38]
               	ldp	x29, x30, [sp, #0x80]
               	ldr	x28, [sp, #0x40]
               	ldp	x26, x27, [sp, #0x30]
               	ldp	x24, x25, [sp, #0x20]
               	ldp	x22, x23, [sp, #0x10]
               	ldp	x20, x21, [sp], #0x90
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0xd0
               	mov	x0, #0x101010101010101  // =72340172838076673
               	str	x0, [sp]
               	mov	x0, #0x201              // =513
               	movk	x0, #0x403, lsl #16
               	movk	x0, #0x605, lsl #32
               	movk	x0, #0x807, lsl #48
               	str	x0, [sp, #0x40]
               	mov	x0, #0x202020202020202  // =144680345676153346
               	str	x0, [sp, #0x8]
               	mov	x0, #0x402              // =1026
               	movk	x0, #0x806, lsl #16
               	movk	x0, #0xc0a, lsl #32
               	movk	x0, #0x100e, lsl #48
               	str	x0, [sp, #0x48]
               	mov	x0, #0x303030303030303  // =217020518514230019
               	str	x0, [sp, #0x10]
               	mov	x0, #0x804              // =2052
               	movk	x0, #0x100c, lsl #16
               	movk	x0, #0x1814, lsl #32
               	movk	x0, #0x201c, lsl #48
               	str	x0, [sp, #0x50]
               	mov	x0, #0x404040404040404  // =289360691352306692
               	str	x0, [sp, #0x18]
               	mov	x0, #0x1008             // =4104
               	movk	x0, #0x2018, lsl #16
               	movk	x0, #0x3028, lsl #32
               	movk	x0, #0x4038, lsl #48
               	str	x0, [sp, #0x58]
               	mov	x0, #0x505              // =1285
               	movk	x0, #0x505, lsl #16
               	movk	x0, #0x505, lsl #32
               	movk	x0, #0x505, lsl #48
               	str	x0, [sp, #0x20]
               	mov	x0, #0x2010             // =8208
               	movk	x0, #0x4030, lsl #16
               	movk	x0, #0x6050, lsl #32
               	movk	x0, #0x8070, lsl #48
               	str	x0, [sp, #0x60]
               	mov	x0, #0x606060606060606  // =434041037028460038
               	str	x0, [sp, #0x28]
               	mov	x0, #0x4020             // =16416
               	movk	x0, #0x8060, lsl #16
               	movk	x0, #0xc0a0, lsl #32
               	movk	x0, #0xe0, lsl #48
               	str	x0, [sp, #0x68]
               	mov	x0, #0x707070707070707  // =506381209866536711
               	str	x0, [sp, #0x30]
               	mov	x0, #0x8040             // =32832
               	movk	x0, #0xc0, lsl #16
               	movk	x0, #0x8141, lsl #32
               	movk	x0, #0x1c1, lsl #48
               	str	x0, [sp, #0x70]
               	mov	x0, #0x808080808080808  // =578721382704613384
               	str	x0, [sp, #0x38]
               	mov	x0, #0x80               // =128
               	movk	x0, #0x181, lsl #16
               	movk	x0, #0x282, lsl #32
               	movk	x0, #0x383, lsl #48
               	str	x0, [sp, #0x78]
               	mov	x0, #0x5a5a             // =23130
               	movk	x0, #0x5a5a, lsl #16
               	movk	x0, #0x5a5a, lsl #32
               	movk	x0, #0x5a5a, lsl #48
               	str	x0, [sp, #0x80]
               	mov	x0, #0x2d2d             // =11565
               	movk	x0, #0x2d2d, lsl #16
               	movk	x0, #0x2d2d, lsl #32
               	movk	x0, #0x2d2d, lsl #48
               	str	x0, [sp, #0x88]
               	mov	x0, #0x9696             // =38550
               	movk	x0, #0x9696, lsl #16
               	movk	x0, #0x9696, lsl #32
               	movk	x0, #0x1696, lsl #48
               	str	x0, [sp, #0x90]
               	mov	x0, #0x4b4b             // =19275
               	movk	x0, #0x4b4b, lsl #16
               	movk	x0, #0x4b4b, lsl #32
               	movk	x0, #0xb4b, lsl #48
               	str	x0, [sp, #0x98]
               	mov	x0, #0xa5a5             // =42405
               	movk	x0, #0xa5a5, lsl #16
               	movk	x0, #0xa5a5, lsl #32
               	movk	x0, #0x5a5, lsl #48
               	str	x0, [sp, #0xa0]
               	mov	x0, #0xd2d2             // =53970
               	movk	x0, #0xd2d2, lsl #16
               	movk	x0, #0xd2d2, lsl #32
               	movk	x0, #0x2d2, lsl #48
               	str	x0, [sp, #0xa8]
               	mov	x0, #0x6969             // =26985
               	movk	x0, #0x6969, lsl #16
               	movk	x0, #0x6969, lsl #32
               	movk	x0, #0x169, lsl #48
               	str	x0, [sp, #0xb0]
               	mov	x0, #0xb4b4             // =46260
               	movk	x0, #0xb4b4, lsl #16
               	movk	x0, #0xb4b4, lsl #32
               	movk	x0, #0xb4, lsl #48
               	str	x0, [sp, #0xb8]
               	mov	x0, #0x5a5a             // =23130
               	movk	x0, #0x5a5a, lsl #16
               	movk	x0, #0x5a5a, lsl #32
               	movk	x0, #0x5a, lsl #48
               	str	x0, [sp, #0xc0]
               	mov	x0, #0x2d2d             // =11565
               	movk	x0, #0x2d2d, lsl #16
               	movk	x0, #0x2d2d, lsl #32
               	movk	x0, #0x2d, lsl #48
               	str	x0, [sp, #0xc8]
               	mov	x0, sp
               	add	x1, sp, #0x40
               	add	x2, sp, #0x80
               	bl	<addr>
               	mov	x0, sp
               	add	x1, sp, #0x40
               	add	x2, sp, #0x80
               	bl	<addr>
               	ldr	x0, [sp]
               	mov	x1, #0x1f               // =31
               	ldr	x2, [sp, #0x8]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	ldr	x2, [sp, #0x10]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	ldr	x2, [sp, #0x18]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	ldr	x2, [sp, #0x20]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	ldr	x2, [sp, #0x28]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	ldr	x2, [sp, #0x30]
               	madd	x0, x0, x1, x2
               	mov	x1, #0x1f               // =31
               	ldr	x2, [sp, #0x38]
               	madd	x0, x0, x1, x2
               	mov	x17, #0x6c84            // =27780
               	movk	x17, #0x4a73, lsl #16
               	movk	x17, #0x5151, lsl #32
               	movk	x17, #0x5151, lsl #48
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	add	sp, sp, #0xd0
               	ldp	x29, x30, [sp], #0x10
               	ret
