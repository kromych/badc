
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
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	mov	x2, #0x1                // =1
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	mov	x0, #0x0                // =0
               	stp	x0, x2, [x1]
               	mov	x4, #0xa                // =10
               	stp	x4, x2, [x1, #0x10]
               	mov	x4, #0x14               // =20
               	stp	x4, x2, [x1, #0x20]
               	mov	x4, #0x1e               // =30
               	stp	x4, x2, [x1, #0x30]
               	mov	x1, #0x3                // =3
               	mov	x2, #0x4                // =4
               	stp	x1, x2, [x3]
               	ret
