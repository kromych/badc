
struct_return_to_global.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x6                // =6
               	mov	x2, #0x1                // =1
               	stp	x1, x2, [x0]
               	mov	x0, #0x0                // =0
               	mov	x3, #0xa                // =10
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	add	x1, x4, x0, lsl #4
               	mul	x5, x0, x3
               	stp	x5, x2, [x1]
               	add	x0, x0, #0x1
               	cmp	w0, #0x4
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x1, x2, [x0]
               	add	x1, x1, x2
               	add	x1, x1, #0x7
               	ldp	x2, x3, [x0, #0x10]
               	add	x2, x2, x3
               	add	x1, x1, x2
               	ldp	x2, x3, [x0, #0x20]
               	add	x2, x2, x3
               	add	x1, x1, x2
               	ldp	x2, x0, [x0, #0x30]
               	add	x0, x2, x0
               	add	x1, x1, x0
               	mov	x2, #0x3                // =3
               	mov	x3, #0x4                // =4
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	stp	x2, x3, [x0]
               	add	x0, x1, #0x7
               	cmp	x0, #0x4e
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ret
