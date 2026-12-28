
computed_goto.aarch64:	file format elf64-littleaarch64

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

<interp>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x2, x0
               	add	x3, sp, #0x8
               	mov	x0, #0x0                // =0
               	adr	x1, <addr>
               	str	x1, [sp, #0x8]
               	adr	x1, <addr>
               	str	x1, [sp, #0x10]
               	adr	x1, <addr>
               	str	x1, [sp, #0x18]
               	mov	x1, #0x1                // =1
               	ldrsw	x5, [x2]
               	add	x4, sp, #0x8
               	ldr	x3, [x3, x5, lsl #3]
               	br	x3
               	add	x3, x1, #0x1
               	ldrsw	x1, [x2, x1, lsl #2]
               	add	x0, x0, x1
               	add	x1, x3, #0x1
               	ldrsw	x3, [x2, x3, lsl #2]
               	ldr	x3, [x4, x3, lsl #3]
               	br	x3
               	add	x3, x1, #0x1
               	ldrsw	x1, [x2, x1, lsl #2]
               	sub	x0, x0, x1
               	add	x1, x3, #0x1
               	ldrsw	x3, [x2, x3, lsl #2]
               	ldr	x3, [x4, x3, lsl #3]
               	br	x3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldr	x16, [x1, #0x10]
               	str	x16, [x0, #0x10]
               	ldr	w16, [x1, #0x18]
               	str	w16, [x0, #0x18]
               	bl	<addr>
               	cmp	w0, #0x7
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
