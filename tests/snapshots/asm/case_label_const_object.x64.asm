
case_label_const_object.x64:	file format elf64-x86-64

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
               	movl	$0x9, <rip> # <addr>
               	cmpl	$0x3e8, <rip> # imm = 0x3E8
                                                # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0xa, %eax
               	retq
