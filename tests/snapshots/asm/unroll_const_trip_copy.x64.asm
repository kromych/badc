
unroll_const_trip_copy.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rcx # <addr>
               	movl	$0x1, %eax
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x7, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0xd, <rip> # <addr>
               	movq	$0x10, <rip> # <addr>
               	movq	$0x13, <rip> # <addr>
               	movq	$0x16, <rip> # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rdx)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rdx)
               	movups	0x30(%rcx), %xmm14
               	movups	%xmm14, 0x30(%rdx)
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	addq	%rdx, %rcx
               	movq	<rip>, %rdx # <addr>
               	leaq	(%rdx,%rdx,2), %rdx
               	addq	%rcx, %rdx
               	movq	<rip>, %rcx # <addr>
               	shlq	$0x2, %rcx
               	addq	%rdx, %rcx
               	movq	<rip>, %rdx # <addr>
               	leaq	(%rdx,%rdx,4), %rdx
               	addq	%rdx, %rcx
               	imulq	$0x6, <rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	imulq	$0x7, <rip>, %rdx # <addr>
               	addq	%rcx, %rdx
               	movq	<rip>, %rcx # <addr>
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	cmpq	$0x1c8, %rcx            # imm = 0x1C8
               	je	<addr>
               	retq
               	xorl	%eax, %eax
               	retq
