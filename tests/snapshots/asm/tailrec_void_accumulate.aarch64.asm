
tailrec_void_accumulate.aarch64:	file format elf64-littleaarch64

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
               	adrp	x2, <page>
               	mov	x0, #0x64               // =100
               	cbz	x0, <addr>
               	ldr	x1, [x2, #0x20]
               	add	x1, x1, x0
               	sub	x0, x0, #0x1
               	cbnz	x0, <addr>
               	str	x1, [x2, #0x20]
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	mov	x17, #0x13ba            // =5050
               	cmp	x0, x17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ret
