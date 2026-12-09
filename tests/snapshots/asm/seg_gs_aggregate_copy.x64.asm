
seg_gs_aggregate_copy.x64:	file format elf64-x86-64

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

<ret_direct>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	(%rsp), %rax
               	movq	%gs:<rip>, %rcx
               	movq	%gs:<rip>, %rdx
               	movq	%gs:<rip>, %rsi
               	movq	%gs:<rip>, %rdi
               	movq	%rcx, (%rax)
               	movq	%rdx, 0x8(%rax)
               	movq	%rsi, 0x10(%rax)
               	movq	%rdi, 0x18(%rax)
               	addq	$0x18, %rsp
               	retq

<asg_from_seg>:
               	movq	%gs:<rip>, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%gs:<rip>, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%gs:<rip>, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%gs:<rip>, %rax
               	movq	%rax, <rip> # <addr>
               	retq

<asg_to_seg>:
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %gs:<rip>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %gs:<rip>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %gs:<rip>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %gs:<rip>
               	retq

<asg_seg_seg>:
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	retq

<ret_ptr>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	(%rsp), %rax
               	movq	%gs:(%rsi), %rcx
               	leaq	0x8(%rsi), %rdx
               	movq	%gs:(%rdx), %rdx
               	leaq	0x10(%rsi), %rdi
               	movq	%gs:(%rdi), %rdi
               	addq	$0x18, %rsi
               	movq	%gs:(%rsi), %rsi
               	movq	%rcx, (%rax)
               	movq	%rdx, 0x8(%rax)
               	movq	%rdi, 0x10(%rax)
               	movq	%rsi, 0x18(%rax)
               	addq	$0x18, %rsp
               	retq

<wr_ptr>:
               	subq	$0x28, %rsp
               	movq	0x30(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x40(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x48(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	(%rsp), %rax
               	movq	%rax, %gs:(%rdi)
               	movq	0x8(%rsp), %rax
               	leaq	0x8(%rdi), %rcx
               	movq	%rax, %gs:(%rcx)
               	movq	0x10(%rsp), %rax
               	leaq	0x10(%rdi), %rcx
               	movq	%rax, %gs:(%rcx)
               	movq	0x18(%rsp), %rax
               	leaq	0x18(%rdi), %rcx
               	movq	%rax, %gs:(%rcx)
               	addq	$0x28, %rsp
               	retq

<cpy_seg_seg>:
               	movq	%gs:(%rsi), %rax
               	movq	%rax, %gs:(%rdi)
               	leaq	0x8(%rsi), %rax
               	movq	%gs:(%rax), %rax
               	leaq	0x8(%rdi), %rcx
               	movq	%rax, %gs:(%rcx)
               	leaq	0x10(%rsi), %rax
               	movq	%gs:(%rax), %rax
               	leaq	0x10(%rdi), %rcx
               	movq	%rax, %gs:(%rcx)
               	leaq	0x18(%rsi), %rax
               	movq	%gs:(%rax), %rax
               	leaq	0x18(%rdi), %rcx
               	movq	%rax, %gs:(%rcx)
               	retq

<init_ptr>:
               	subq	$0x38, %rsp
               	movq	%rdi, (%rsp)
               	movq	%gs:(%rsi), %rax
               	leaq	0x8(%rsi), %rcx
               	movq	%gs:(%rcx), %rcx
               	leaq	0x10(%rsi), %rdx
               	movq	%gs:(%rdx), %rdx
               	addq	$0x18, %rsi
               	movq	%gs:(%rsi), %rsi
               	leaq	0x10(%rsp), %rdi
               	movq	%rax, 0x10(%rsp)
               	movq	%rcx, 0x18(%rsp)
               	movq	%rdx, 0x20(%rsp)
               	movq	%rsi, 0x28(%rsp)
               	movq	(%rsp), %rax
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rdi), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	addq	$0x38, %rsp
               	retq

<sum_pt>:
               	subq	$0x28, %rsp
               	movq	0x30(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x40(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x48(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	(%rsp), %rax
               	movl	0x8(%rsp), %ecx
               	addq	%rcx, %rax
               	movl	0x10(%rsp), %ecx
               	addq	%rcx, %rax
               	movq	0x18(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	$0x28, %rsp
               	retq

<pass_ptr>:
               	movq	%gs:(%rdi), %rax
               	leaq	0x8(%rdi), %rcx
               	movq	%gs:(%rcx), %rcx
               	leaq	0x10(%rdi), %rdx
               	movq	%gs:(%rdx), %rdx
               	leaq	0x18(%rdi), %rsi
               	movq	%gs:(%rsi), %rsi
               	movl	%ecx, %ecx
               	addq	%rcx, %rax
               	movl	%edx, %ecx
               	addq	%rcx, %rax
               	addq	%rsi, %rax
               	retq

<ret_nested>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	(%rsp), %rax
               	leaq	0x20(%rsi), %rcx
               	movq	%gs:(%rcx), %rcx
               	leaq	0x28(%rsi), %rdx
               	movq	%gs:(%rdx), %rdx
               	leaq	0x30(%rsi), %rdi
               	movq	%gs:(%rdi), %rdi
               	addq	$0x38, %rsi
               	movq	%gs:(%rsi), %rsi
               	movq	%rcx, (%rax)
               	movq	%rdx, 0x8(%rax)
               	movq	%rdi, 0x10(%rax)
               	movq	%rsi, 0x18(%rax)
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x68, %rsp
               	movabsq	$-0x112053135014111, %rax # imm = 0xFEEDFACECAFEBEEF
               	movq	%rax, <rip> # <addr>
               	movl	$0x11223344, <rip> # imm = 0x11223344
                                                # <addr>
               	movl	$0x55667788, <rip> # imm = 0x55667788
                                                # <addr>
               	movabsq	$0x123456789abcdef, %rcx # imm = 0x123456789ABCDEF
               	movq	%rcx, <rip> # <addr>
               	movq	%rax, %gs:<rip>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %gs:<rip>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %gs:<rip>
               	movq	%rcx, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	%gs:<rip>, %eax
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	jne	<addr>
               	movl	%gs:<rip>, %eax
               	cmpl	$0x55667788, %eax       # imm = 0x55667788
               	jne	<addr>
               	movq	%gs:<rip>, %rax
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movq	%rax, %gs:<rip>
               	movq	%gs:<rip>, %rax
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	%gs:<rip>, %eax
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	jne	<addr>
               	movl	%gs:<rip>, %eax
               	cmpl	$0x55667788, %eax       # imm = 0x55667788
               	jne	<addr>
               	movq	%gs:<rip>, %rax
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	%gs:<rip>, %rax
               	movq	%gs:<rip>, %rcx
               	movq	%gs:<rip>, %rdx
               	movq	%gs:<rip>, %rsi
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$0x11223344, %ecx       # imm = 0x11223344
               	jne	<addr>
               	cmpl	$0x55667788, %edx       # imm = 0x55667788
               	jne	<addr>
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	movq	%rsi, %rax
               	cmpq	%r11, %rsi
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	$0x0, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movq	$0x0, <rip> # <addr>
               	movq	%gs:<rip>, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%gs:<rip>, %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%gs:<rip>, %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%gs:<rip>, %rcx
               	movq	%rcx, <rip> # <addr>
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x55667788, %eax       # imm = 0x55667788
               	jne	<addr>
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	movq	%rcx, %rax
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x9e, %eax
               	movl	$0x1001, %edi           # imm = 0x1001
               	leaq	<rip>, %rsi # <addr>
               	syscall
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x20, %edi
               	movabsq	$-0x112053135014111, %rcx # imm = 0xFEEDFACECAFEBEEF
               	movabsq	$0x123456789abcdef, %r8 # imm = 0x123456789ABCDEF
               	movq	%rcx, %gs:(%rax)
               	movl	$0x8, %ecx
               	movq	$0x11223344, %gs:(%rcx) # imm = 0x11223344
               	movl	$0x10, %edx
               	movq	$0x55667788, %gs:(%rdx) # imm = 0x55667788
               	movl	$0x18, %esi
               	movq	%r8, %gs:(%rsi)
               	movq	%gs:(%rax), %r8
               	movq	%r8, %gs:(%rdi)
               	movq	%gs:(%rcx), %r9
               	movl	$0x28, %r8d
               	movq	%r9, %gs:(%r8)
               	movq	%gs:(%rdx), %r10
               	movl	$0x30, %r9d
               	movq	%r10, %gs:(%r9)
               	movq	%gs:(%rsi), %r11
               	movl	$0x38, %r10d
               	movq	%r11, %gs:(%r10)
               	movl	$0x40, %r11d
               	movq	%r10, 0x8(%rsp)
               	movabsq	$0x7777777777777777, %r10 # imm = 0x7777777777777777
               	movq	%r10, 0x58(%rsp)
               	movq	%r9, (%rsp)
               	movq	0x58(%rsp), %r9
               	movq	%r9, %gs:(%r11)
               	movl	$0x8, %r11d
               	movq	%gs:(%r11), %r11
               	movl	%r11d, %r11d
               	movq	%gs:(%rax), %r10
               	movq	%r10, 0x58(%rsp)
               	movq	%r11, %r10
               	movq	0x58(%rsp), %r11
               	addq	%r10, %r11
               	movl	$0x10, %r10d
               	movq	%r10, 0x58(%rsp)
               	movq	%gs:(%r10), %r10
               	movq	%r10, 0x58(%rsp)
               	movl	%r10d, %r10d
               	movq	%r10, 0x58(%rsp)
               	addq	0x58(%rsp), %r11
               	movl	$0x18, %r10d
               	movq	%r10, 0x58(%rsp)
               	movq	%gs:(%r10), %r10
               	movq	%r10, 0x58(%rsp)
               	movq	%r11, %r10
               	addq	0x58(%rsp), %r10
               	movq	%r10, 0x58(%rsp)
               	movq	%gs:(%rax), %r11
               	movq	%r11, 0x50(%rsp)
               	movq	%gs:(%rsi), %r11
               	movq	%r11, 0x48(%rsp)
               	movq	%gs:(%rcx), %r11
               	movq	%r11, 0x40(%rsp)
               	movq	%gs:(%rdx), %rdx
               	movq	%gs:(%rdi), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	0x8(%rsp), %r10
               	movq	%gs:(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	%gs:(%r8), %r8
               	movq	(%rsp), %r9
               	movq	%gs:(%r9), %r9
               	movl	$0x20, %eax
               	movq	%gs:(%rax), %r10
               	movq	%r10, 0x28(%rsp)
               	movl	$0x38, %eax
               	movq	%gs:(%rax), %r10
               	movq	%r10, 0x20(%rsp)
               	movl	$0x28, %eax
               	movq	%gs:(%rax), %r10
               	movq	%r10, 0x18(%rsp)
               	movl	$0x30, %eax
               	movq	%gs:(%rax), %r10
               	movq	%r10, 0x10(%rsp)
               	movl	$0x9e, %eax
               	movl	$0x1001, %edi           # imm = 0x1001
               	xorl	%esi, %esi
               	syscall
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	0x50(%rsp), %rax
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	0x40(%rsp), %rax
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	jne	<addr>
               	cmpl	$0x55667788, %edx       # imm = 0x55667788
               	jne	<addr>
               	movq	0x48(%rsp), %rax
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	0x38(%rsp), %rax
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$0x11223344, %r8d       # imm = 0x11223344
               	jne	<addr>
               	cmpl	$0x55667788, %r9d       # imm = 0x55667788
               	jne	<addr>
               	movq	0x30(%rsp), %rax
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	0x28(%rsp), %rax
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	jne	<addr>
               	movq	0x10(%rsp), %rax
               	cmpl	$0x55667788, %eax       # imm = 0x55667788
               	jne	<addr>
               	movq	0x20(%rsp), %rax
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	0x58(%rsp), %rax
               	movabsq	$0x114036bb3337aa, %r11 # imm = 0x114036BB3337AA
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x55667788, %eax       # imm = 0x55667788
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x112053135014111, %r11 # imm = 0xFEEDFACECAFEBEEF
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x11223344, %eax       # imm = 0x11223344
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x55667788, %eax       # imm = 0x55667788
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x7777777777777777, %r11 # imm = 0x7777777777777777
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x68, %rsp
               	retq
