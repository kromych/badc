
const_object_member_fold.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	cmpl	$0x14, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x30ae, <rip> # imm = 0x30AE
                                                # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpl	$0x6, 0x8(%rcx)
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpl	$0x1e, (%rcx)
               	je	<addr>
               	orq	$0x4, %rax
               	cmpl	$0xc8, <rip> # <addr>
               	jne	<addr>
               	cmpl	$-0x5, <rip> # <addr>
               	je	<addr>
               	orq	$0x8, %rax
               	movq	%rax, %rcx
               	orq	$0x10, %rcx
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	cmovneq	%rcx, %rax
               	cmovpq	%rcx, %rax
               	cmpl	$0x1020304, <rip> # imm = 0x1020304
                                                # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	orq	$0x20, %rax
               	movq	%rax, %rcx
               	orq	$0x40, %rcx
               	cmpl	$0x1e, <rip> # <addr>
               	cmovneq	%rcx, %rax
               	retq
