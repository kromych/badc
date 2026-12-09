
tailrec_void_accumulate.x64:	file format elf64-x86-64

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
               	movl	$0x64, %eax
               	addq	%rax, <rip> # <addr>
               	decq	%rax
               	testl	%eax, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	cmpq	$0x13ba, <rip> # imm = 0x13BA
                                                # <addr>
               	cmovneq	%rcx, %rax
               	retq
