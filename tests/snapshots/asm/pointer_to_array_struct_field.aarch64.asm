
pointer_to_array_struct_field.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x40
               	mov	x3, sp
               	cbnz	x3, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x10000            // =65536
               	str	w0, [sp]
               	mov	x0, #0x2                // =2
               	movk	x0, #0x3, lsl #16
               	str	w0, [sp, #0x4]
               	mov	x0, #0x4                // =4
               	movk	x0, #0x5, lsl #16
               	str	w0, [sp, #0x8]
               	mov	x0, #0x6                // =6
               	movk	x0, #0x7, lsl #16
               	str	w0, [sp, #0xc]
               	mov	x0, #0x64               // =100
               	movk	x0, #0x65, lsl #16
               	str	w0, [sp, #0x10]
               	mov	x0, #0x66               // =102
               	movk	x0, #0x67, lsl #16
               	str	w0, [sp, #0x14]
               	mov	x0, #0x68               // =104
               	movk	x0, #0x69, lsl #16
               	str	w0, [sp, #0x18]
               	mov	x0, #0x6a               // =106
               	movk	x0, #0x6b, lsl #16
               	str	w0, [sp, #0x1c]
               	mov	x0, #0xc8               // =200
               	movk	x0, #0xc9, lsl #16
               	str	w0, [sp, #0x20]
               	mov	x0, #0xca               // =202
               	movk	x0, #0xcb, lsl #16
               	str	w0, [sp, #0x24]
               	mov	x0, #0xcc               // =204
               	movk	x0, #0xcd, lsl #16
               	str	w0, [sp, #0x28]
               	mov	x0, #0xce               // =206
               	movk	x0, #0xcf, lsl #16
               	str	w0, [sp, #0x2c]
               	mov	x0, #0x12c              // =300
               	movk	x0, #0x12d, lsl #16
               	str	w0, [sp, #0x30]
               	mov	x0, #0x12e              // =302
               	movk	x0, #0x12f, lsl #16
               	str	w0, [sp, #0x34]
               	mov	x0, #0x130              // =304
               	movk	x0, #0x131, lsl #16
               	str	w0, [sp, #0x38]
               	mov	x0, #0x132              // =306
               	movk	x0, #0x133, lsl #16
               	str	w0, [sp, #0x3c]
               	mov	x4, #0x0                // =0
               	mov	x5, #0x64               // =100
               	mov	x2, x4
               	add	x0, x3, x2, lsl #4
               	ldrsh	x6, [x0]
               	mul	x1, x2, x5
               	cmp	w6, w1
               	b.ne	<addr>
               	mov	x8, #0x1                // =1
               	ldrsh	x6, [x0, #0x2]
               	add	x7, x1, #0x1
               	cmp	w6, w7
               	b.ne	<addr>
               	mov	x8, #0x2                // =2
               	ldrsh	x6, [x0, #0x4]
               	add	x7, x1, #0x2
               	cmp	w6, w7
               	b.ne	<addr>
               	mov	x8, #0x3                // =3
               	ldrsh	x6, [x0, #0x6]
               	add	x7, x1, #0x3
               	cmp	w6, w7
               	b.ne	<addr>
               	mov	x8, #0x4                // =4
               	ldrsh	x6, [x0, #0x8]
               	add	x7, x1, #0x4
               	cmp	w6, w7
               	b.ne	<addr>
               	mov	x8, #0x5                // =5
               	ldrsh	x6, [x0, #0xa]
               	add	x7, x1, #0x5
               	cmp	w6, w7
               	b.ne	<addr>
               	mov	x8, #0x6                // =6
               	ldrsh	x6, [x0, #0xc]
               	add	x7, x1, #0x6
               	cmp	w6, w7
               	b.ne	<addr>
               	mov	x6, #0x7                // =7
               	ldrsh	x0, [x0, #0xe]
               	add	x1, x1, #0x7
               	cmp	w0, w1
               	b.ne	<addr>
               	add	x2, x2, #0x1
               	cmp	w2, #0x4
               	b.lt	<addr>
               	mov	x0, #-0x1               // =-1
               	strh	w0, [sp]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x6
               	lsl	x0, x2, #3
               	add	x0, x0, #0xa
               	add	x0, x0, x4
               	add	sp, sp, #0x40
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x4, x8
               	b	<addr>
               	mov	x4, x8
               	b	<addr>
               	mov	x4, x8
               	b	<addr>
               	mov	x4, x8
               	b	<addr>
               	mov	x4, x8
               	b	<addr>
               	mov	x4, x8
               	b	<addr>
