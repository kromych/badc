
typedef_pointer_array.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	cmpl	$0x12, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	cmpl	$0x64, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x12c, <rip> # imm = 0x12C
                                                # <addr>
               	je	<addr>
               	movl	$0x23, %eax
               	retq
               	xorl	%eax, %eax
               	jmp	<addr>
