
init_paren_cond_operator_chain.x64:	file format elf64-x86-64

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
               	cmpw	$0xc2c2, <rip> # imm = 0xC2C2
                                                # <addr>
               	jne	<addr>
               	cmpb	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpb	$0x8, <rip> # <addr>
               	jne	<addr>
               	movzbq	<rip>, %rax # <addr>
               	andl	$0x1, %eax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpw	$0xc4, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpb	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	xorl	%eax, %eax
               	retq
