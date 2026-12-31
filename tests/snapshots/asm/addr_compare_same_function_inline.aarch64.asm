
addr_compare_same_function_inline.aarch64:	file format elf64-littleaarch64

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
               	ldrsw	x0, [x1, #0x20]
               	add	x0, x0, #0x1
               	str	w0, [x1, #0x20]
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	ret
               	cmp	w0, #0x1
               	mov	x17, #0x3               // =3
               	csel	x0, xzr, x17, eq
               	ret
