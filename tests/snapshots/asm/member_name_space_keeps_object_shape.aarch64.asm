
member_name_space_keeps_object_shape.aarch64:	file format elf64-littleaarch64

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

<main>:
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x100000000        // =4294967296
               	str	x2, [x1]
               	mov	x2, #0x2                // =2
               	movk	x2, #0x3, lsl #32
               	str	x2, [x1, #0x8]
               	mov	x2, #0x4                // =4
               	movk	x2, #0x5, lsl #32
               	str	x2, [x1, #0x10]
               	mov	x2, #0x6                // =6
               	movk	x2, #0x7, lsl #32
               	str	x2, [x1, #0x18]
               	mov	x2, #0x8                // =8
               	movk	x2, #0x9, lsl #32
               	str	x2, [x1, #0x20]
               	mov	x2, #0xa                // =10
               	movk	x2, #0xb, lsl #32
               	str	x2, [x1, #0x28]
               	mov	x2, #0xc                // =12
               	movk	x2, #0xd, lsl #32
               	str	x2, [x1, #0x30]
               	mov	x2, #0xe                // =14
               	movk	x2, #0xf, lsl #32
               	str	x2, [x1, #0x38]
               	mov	x2, #0x10               // =16
               	movk	x2, #0x11, lsl #32
               	str	x2, [x1, #0x40]
               	mov	x2, #0x12               // =18
               	movk	x2, #0x13, lsl #32
               	str	x2, [x1, #0x48]
               	mov	x2, #0x14               // =20
               	movk	x2, #0x15, lsl #32
               	str	x2, [x1, #0x50]
               	mov	x2, #0x16               // =22
               	movk	x2, #0x17, lsl #32
               	str	x2, [x1, #0x58]
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x2, #0x100000000        // =4294967296
               	str	x2, [x1]
               	mov	x2, #0x2                // =2
               	movk	x2, #0x3, lsl #32
               	str	x2, [x1, #0x8]
               	mov	x2, #0xa                // =10
               	movk	x2, #0xb, lsl #32
               	str	x2, [x1, #0x10]
               	mov	x2, #0xc                // =12
               	movk	x2, #0xd, lsl #32
               	str	x2, [x1, #0x18]
               	mov	x2, #0x14               // =20
               	movk	x2, #0x15, lsl #32
               	str	x2, [x1, #0x20]
               	mov	x2, #0x16               // =22
               	movk	x2, #0x17, lsl #32
               	str	x2, [x1, #0x28]
               	ret
