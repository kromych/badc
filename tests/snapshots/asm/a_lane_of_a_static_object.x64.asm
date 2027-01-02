
a_lane_of_a_static_object.x64:	file format elf64-x86-64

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

<insert>:
               	movups	(%rdi), %xmm0
               	movl	<rip>, %eax # <addr>
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	movl	<rip>, %eax # <addr>
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	movups	%xmm0, (%rdi)
               	retq

<insert_double>:
               	movups	(%rdi), %xmm0
               	movsd	<rip>, %xmm1 # <addr>
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	movups	%xmm0, (%rdi)
               	retq

<insert_bytes>:
               	movups	(%rdi), %xmm0
               	movzbq	<rip>, %rax # <addr>
               	vpinsrb	$0x3, %eax, %xmm0, %xmm0
               	movzbq	<rip>, %rax # <addr>
               	vpinsrb	$0x9, %eax, %xmm0, %xmm0
               	movups	%xmm0, (%rdi)
               	retq

<extract>:
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vaddpd	%xmm2, %xmm2, %xmm1
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	movl	%eax, <rip> # <addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	movl	%eax, <rip> # <addr>
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movsd	%xmm0, <rip> # <addr>
               	vpermilpd	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0]
               	movsd	%xmm0, <rip> # <addr>
               	retq

<add_one_object>:
               	movups	(%rsi), %xmm0
               	movl	<rip>, %eax # <addr>
               	vmovd	%eax, %xmm1
               	vpbroadcastd	%xmm1, %xmm1
               	vpaddd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, (%rdi)
               	retq

<main>:
               	subq	$0x58, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x20(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x30(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	callq	<addr>
               	cmpl	$0x1, (%rsp)
               	jne	<addr>
               	cmpl	$0x28, 0x4(%rsp)
               	jne	<addr>
               	cmpl	$0x32, 0x8(%rsp)
               	jne	<addr>
               	cmpl	$0x4, 0xc(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	movsd	0x10(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x18(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	cmpb	$0x0, 0x22(%rsp)
               	jne	<addr>
               	cmpb	$0x7, 0x23(%rsp)
               	jne	<addr>
               	cmpb	$0x9, 0x29(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x58, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	movups	0x10(%rsp), %xmm2
               	movapd	%xmm0, %xmm1
               	callq	<addr>
               	cmpl	$0x64, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8, <rip> # <addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x40(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	callq	<addr>
               	cmpl	$0x33, 0x40(%rsp)
               	jne	<addr>
               	cmpl	$0x34, 0x44(%rsp)
               	jne	<addr>
               	cmpl	$0x35, 0x48(%rsp)
               	jne	<addr>
               	cmpl	$0x36, 0x4c(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x58, %rsp
               	retq
