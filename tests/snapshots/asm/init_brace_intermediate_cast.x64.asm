
init_brace_intermediate_cast.x64:	file format elf64-x86-64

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
               	cmpq	$-0x6db6db6d, <rip> # imm = 0x92492493
                                                # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpq	$-0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpq	$-0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpq	$-0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpq	$-0x6db6db6d, <rip> # imm = 0x92492493
                                                # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpl	$-0x38, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpl	$0xffff8000, <rip> # imm = 0xFFFF8000
                                                # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	cmpq	$-0x6db6db6d, <rip> # imm = 0x92492493
                                                # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpq	$-0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpl	$-0x38, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	cmpq	$-0x6db6db6d, <rip> # imm = 0x92492493
                                                # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	cmpq	$-0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	xorl	%eax, %eax
               	retq
